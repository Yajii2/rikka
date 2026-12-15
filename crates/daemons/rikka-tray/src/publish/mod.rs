mod item;

use std::collections::HashMap;
use std::sync::Arc;

use rikka_bus::{
    Apply, EventSink, Handler, Notifier, Picture, Rule, Service, Signals, StartError, Watch,
};
use rikka_sync::Mutex;
use zbus::Connection;
use zbus::connection::Builder;
use zbus::message::Message;

use crate::proxies::{ITEM, WATCHER, WatcherProxy};
use crate::request::Scroll;
use item::StatusItem;

const BUS: &str = "org.freedesktop.DBus";
const PATH_PREFIX: &str = "/StatusNotifierItem";
const NAME_PREFIX: &str = "org.kde.StatusNotifierItem";
const NEW_ICON: &str = "NewIcon";
const NEW_TITLE: &str = "NewTitle";
const NEW_TOOLTIP: &str = "NewToolTip";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Bus {
    Session,
    Address(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PublishedItem {
    pub name: String,
    pub title: String,
    pub picture: Picture,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Press {
    Activate { at: (i32, i32) },
    Secondary { at: (i32, i32) },
    ContextMenu { at: (i32, i32) },
    Scroll(Scroll),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pressed {
    pub key: u64,
    pub press: Press,
}

#[derive(Debug)]
pub struct Publisher(Service<Publishing>);

impl Publisher {
    pub fn start(
        bus: Bus,
        on_press: impl Fn(Pressed) + Send + Sync + 'static,
    ) -> Result<Publisher, StartError> {
        Service::start(bus, EventSink::new(on_press), |error| {
            tracing::info!("cannot publish tray items: {error}");
        })
        .map(Publisher)
    }

    pub fn show(&self, key: u64, item: PublishedItem) {
        self.0.send(Publish::Show { key, item });
    }

    pub fn remove(&self, key: u64) {
        self.0.send(Publish::Remove { key });
    }
}

pub(crate) enum Publish {
    Show { key: u64, item: PublishedItem },
    Remove { key: u64 },
}

pub(crate) enum Heard {
    Pressed(Pressed),
    WatcherArrived,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Unrecorded;

impl Apply<Pressed> for Unrecorded {
    fn apply(&mut self, _pressed: Pressed) -> bool {
        false
    }
}

pub(crate) type Shared = Arc<Mutex<PublishedItem>>;

pub(crate) struct Publishing {
    connection: Connection,
    notifier: Notifier<Publishing>,
    serials: u64,
    published: HashMap<u64, Published>,
    _watcher: Option<Watch>,
}

struct Published {
    name: String,
    path: String,
    shared: Shared,
}

impl Handler for Publishing {
    type Config = Bus;
    type Request = Publish;
    type Notice = Heard;
    type Event = Pressed;
    type State = Unrecorded;

    const THREAD_NAME: &'static str = "rikka-tray-items";
    const UNAVAILABLE: &'static str = "this session cannot show tray items";

    fn open(
        bus: Bus,
        notifier: Notifier<Publishing>,
        _events: &EventSink<Pressed>,
    ) -> Result<Publishing, StartError> {
        let connection = match bus {
            Bus::Session => zbus::block_on(Connection::session())?,
            Bus::Address(address) => zbus::block_on(Builder::address(address.as_str()).build())?,
        };
        let arrivals = notifier.clone();
        let watcher = Signals::new()
            .rule(
                Rule::new()
                    .sender(BUS)
                    .interface(BUS)
                    .member("NameOwnerChanged")
                    .arg(0, WATCHER),
            )
            .each(&connection, arrived, move |()| {
                arrivals.notify(Heard::WatcherArrived)
            })
            .inspect_err(|error| tracing::warn!("failed to follow the tray watcher: {error}"))
            .ok();
        Ok(Publishing {
            connection,
            notifier,
            serials: 0,
            published: HashMap::new(),
            _watcher: watcher,
        })
    }

    fn handle_request(&mut self, request: Publish, _events: &EventSink<Pressed>) {
        match request {
            Publish::Show { key, item } => self.show(key, item),
            Publish::Remove { key } => self.remove(key),
        }
    }

    fn handle_notice(&mut self, notice: Heard, events: &EventSink<Pressed>) {
        match notice {
            Heard::Pressed(pressed) => events.emit(pressed),
            Heard::WatcherArrived => {
                for published in self.published.values() {
                    register(&self.connection, published);
                }
            }
        }
    }

    fn replaces(pending: &Publish, next: &Publish) -> bool {
        matches!(
            (pending, next),
            (Publish::Show { key: pending, .. }, Publish::Show { key: next, .. }) if pending == next
        )
    }
}

impl Publishing {
    fn show(&mut self, key: u64, item: PublishedItem) {
        if let Some(published) = self.published.get(&key) {
            let previous = std::mem::replace(&mut *published.shared.lock(), item.clone());
            let mut changed = Vec::new();
            if previous.picture != item.picture {
                changed.push(NEW_ICON);
            }
            if previous.title != item.title {
                changed.extend([NEW_TITLE, NEW_TOOLTIP]);
            }
            for signal in changed {
                emit(&self.connection, &published.path, signal);
            }
            return;
        }
        self.serials += 1;
        let path = format!("{PATH_PREFIX}/{}", self.serials);
        let name = format!("{NAME_PREFIX}-{}-{}", std::process::id(), self.serials);
        let shared = Arc::new(Mutex::new(item));
        let status = StatusItem::new(key, Arc::clone(&shared), self.notifier.clone());
        let server = self.connection.object_server();
        if let Err(error) = zbus::block_on(server.at(path.as_str(), status)) {
            return tracing::warn!("failed to serve tray item {path}: {error}");
        }
        if let Err(error) = zbus::block_on(self.connection.request_name(name.as_str())) {
            tracing::warn!("failed to name tray item {name}: {error}");
            self.unserve(&path);
            return;
        }
        let published = Published { name, path, shared };
        register(&self.connection, &published);
        self.published.insert(key, published);
    }

    fn remove(&mut self, key: u64) {
        let Some(published) = self.published.remove(&key) else {
            return;
        };
        if let Err(error) = zbus::block_on(self.connection.release_name(published.name.as_str())) {
            tracing::debug!("failed to release tray item {}: {error}", published.name);
        }
        self.unserve(&published.path);
    }

    fn unserve(&self, path: &str) {
        let server = self.connection.object_server();
        if let Err(error) = zbus::block_on(server.remove::<StatusItem, _>(path)) {
            tracing::debug!("failed to stop serving tray item {path}: {error}");
        }
    }
}

fn register(connection: &Connection, published: &Published) {
    let service = format!("{}{}", published.name, published.path);
    let registered = zbus::block_on(WatcherProxy::new(connection))
        .and_then(|watcher| zbus::block_on(watcher.register_status_notifier_item(&service)));
    if let Err(error) = registered {
        tracing::debug!("no tray watcher took {service} yet: {error}");
    }
}

fn emit(connection: &Connection, path: &str, signal: &str) {
    let emitted = zbus::block_on(connection.emit_signal(None::<&str>, path, ITEM, signal, &()));
    if let Err(error) = emitted {
        tracing::debug!("failed to announce {signal} on {path}: {error}");
    }
}

fn arrived(message: &Message) -> Option<()> {
    let (_, _, owner): (String, String, String) = message.body().deserialize().ok()?;
    (!owner.is_empty()).then_some(())
}
