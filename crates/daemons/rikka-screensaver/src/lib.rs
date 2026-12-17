mod inhibitions;
mod server;

use std::sync::Arc;

use rikka_bus::{Bus, Rule, Signals, Watch};
use zbus::Connection;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

pub use inhibitions::Inhibition;

use inhibitions::Inhibitions;
use server::Server;

const NAME: &str = "org.freedesktop.ScreenSaver";
const PATHS: [&str; 2] = ["/org/freedesktop/ScreenSaver", "/ScreenSaver"];
const BUS: &str = "org.freedesktop.DBus";

/// Serves `org.freedesktop.ScreenSaver`, through which programs keep the session from idling. An inhibition lasts until its program releases it or leaves the bus.
#[derive(Debug)]
pub struct ScreenSaver {
    inhibitions: Arc<Inhibitions>,
    _connection: Connection,
    _departures: Watch,
}

impl ScreenSaver {
    /// Watches for departing senders, then takes the name on a bus; `changed` runs on a bus
    /// thread, in order, whenever the session becomes inhibited or free again. It must not block.
    pub fn start(
        bus: &Bus,
        changed: impl Fn(bool) + Send + Sync + 'static,
    ) -> zbus::Result<ScreenSaver> {
        let inhibitions = Arc::new(Inhibitions::new(Box::new(changed)));
        let mut builder = bus.builder();
        for path in PATHS {
            builder = builder.serve_at(path, Server::new(Arc::clone(&inhibitions)));
        }
        let connection = zbus::block_on(builder.build())?;
        let leaving = Arc::clone(&inhibitions);
        let departures = Signals::new()
            .rule(
                Rule::new()
                    .sender(BUS)
                    .interface(BUS)
                    .member("NameOwnerChanged"),
            )
            .each(
                &connection,
                |message| {
                    let (name, _, owner): (String, String, String) =
                        message.body().deserialize().ok()?;
                    owner.is_empty().then_some(name)
                },
                move |departed| {
                    leaving.forget(&departed);
                    true
                },
            )?;
        let claimed = zbus::block_on(
            connection.request_name_with_flags(NAME, RequestNameFlags::DO_NOT_QUEUE),
        )?;
        if claimed != RequestNameReply::PrimaryOwner {
            return Err(zbus::Error::NameTaken);
        }
        Ok(ScreenSaver {
            inhibitions,
            _connection: connection,
            _departures: departures,
        })
    }

    /// The inhibitions held now, oldest first.
    #[must_use]
    pub fn inhibitions(&self) -> Vec<Inhibition> {
        self.inhibitions.held()
    }
}
