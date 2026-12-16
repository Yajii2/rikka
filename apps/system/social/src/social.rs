use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use rikka_app::WindowShape;
use rikka_app::prelude::*;
use social_kit::{Address, Opening, Saves, ViewId};
use social_surface::{Opener, Request, Room, Surface};
use social_workspace::{Half, Layouts, Opened, PaneId, Side, Tree, Workspace};

use crate::finder::Finder;
use crate::naming::Naming;
use crate::sharing::Sharing;

const TRAIL: usize = 8;
const SAVING: &str = "social-save-layouts";
const SAVE_PAUSE: Duration = Duration::from_secs(1);
pub(crate) const RAIL: f32 = 72.0;
pub(crate) const CAPTION: f32 = 40.0;
pub(crate) const HEADER: f32 = 40.0;
pub(crate) const GUTTER: f32 = 6.0;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Pick {
    pub(crate) service: &'static str,
    pub(crate) account: String,
    pub(crate) id: String,
    pub(crate) view: ViewId,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Shown {
    Start,
    Service { service: &'static str, view: ViewId },
    Inbox(Option<Pick>),
    Alerts,
    Saved,
}

impl Shown {
    fn view(&self) -> Option<(&'static str, ViewId)> {
        match self {
            Shown::Service { service, view } => Some((service, *view)),
            Shown::Inbox(Some(pick)) => Some((pick.service, pick.view)),
            Shown::Start | Shown::Inbox(None) | Shown::Alerts | Shown::Saved => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pane {
    trail: Vec<Shown>,
}

impl Pane {
    fn new(shown: Shown) -> Pane {
        Pane { trail: vec![shown] }
    }

    pub(crate) fn shown(&self) -> &Shown {
        self.trail.last().unwrap_or(&Shown::Start)
    }

    fn views(&self) -> impl Iterator<Item = (&'static str, ViewId)> + '_ {
        self.trail.iter().filter_map(Shown::view)
    }

    fn rooms(&self, shown: Size) -> impl Iterator<Item = (&'static str, ViewId, Room)> + '_ {
        let last = self.trail.len().saturating_sub(1);
        self.trail.iter().enumerate().filter_map(move |(at, held)| {
            let (service, view) = held.view()?;
            let room = match at == last {
                true => Room::Shown(shown),
                false => Room::Hidden,
            };
            Some((service, view, room))
        })
    }
}

#[derive(State)]
pub(crate) struct Social {
    #[state]
    pub(crate) services: Vec<Box<dyn Surface>>,
    #[untracked]
    opener: Opener,
    #[untracked]
    requests: Option<UnboundedReceiver<Request>>,
    #[untracked]
    pub(crate) layouts: Layouts,
    pub(crate) named: Tracked<Vec<String>>,
    #[untracked]
    pub(crate) saves: Saves,
    pub(crate) saved: Revision,
    pub(crate) workspace: Tracked<Workspace>,
    pub(crate) panes: Tracked<BTreeMap<PaneId, Pane>>,
    pub(crate) detached: Tracked<BTreeSet<PaneId>>,
    #[untracked]
    pub(crate) satellites: BTreeMap<PaneId, UnboundedSender<()>>,
    #[untracked]
    pub(crate) satellite_sizes: BTreeMap<PaneId, Size>,
    #[untracked]
    size: Size,
    pub(crate) seen: Tracked<i64>,
    pub(crate) seen_before: Tracked<i64>,
    pub(crate) quiet: Tracked<bool>,
    #[untracked]
    focused_before: Option<PaneId>,
    #[state]
    pub(crate) finder: Finder,
    #[state]
    pub(crate) sharing: Sharing,
    #[state]
    pub(crate) naming: Naming,
}

impl Social {
    pub(crate) fn new(
        services: Vec<Box<dyn Surface>>,
        opener: Opener,
        requests: UnboundedReceiver<Request>,
        layouts: Layouts,
        saves: Saves,
    ) -> Social {
        let workspace = Workspace::new();
        let first = workspace.focus();
        Social {
            services,
            opener,
            requests: Some(requests),
            named: Tracked::new(
                layouts
                    .named()
                    .iter()
                    .map(|named| named.name.clone())
                    .collect(),
            ),
            seen: Tracked::new(layouts.seen()),
            seen_before: Tracked::new(layouts.seen()),
            quiet: Tracked::new(layouts.is_quiet()),
            layouts,
            saves,
            saved: Revision::new(),
            workspace: Tracked::new(workspace),
            panes: Tracked::new(BTreeMap::from([(first, Pane::new(Shown::Start))])),
            detached: Tracked::new(BTreeSet::new()),
            satellites: BTreeMap::new(),
            satellite_sizes: BTreeMap::new(),
            size: Size::new(crate::WIDTH, crate::HEIGHT),
            focused_before: None,
            finder: Finder::new(),
            sharing: Sharing::new(),
            naming: Naming::new(),
        }
    }

    pub(crate) fn surface(&self, service: &str) -> Option<&dyn Surface> {
        self.services
            .iter()
            .find(|surface| surface.service().slug == service)
            .map(|surface| &**surface)
    }

    fn surface_mut(&mut self, service: &str) -> Option<&mut Box<dyn Surface>> {
        self.services
            .iter_mut()
            .find(|surface| surface.service().slug == service)
    }

    pub(crate) fn focus(&self) -> PaneId {
        self.workspace.focus()
    }

    pub(crate) fn shown(&self, pane: PaneId) -> Shown {
        self.panes
            .get(&pane)
            .map_or(Shown::Start, |pane| pane.shown().clone())
    }

    pub(crate) fn start(&mut self) {
        let quiet = *self.quiet;
        for surface in &mut self.services {
            surface.start();
            surface.quiet(quiet);
        }
        if let Some(requests) = self.requests.take() {
            stream(requests, Social::request);
        }
        let last = self.layouts.last().cloned();
        match last.and_then(|tree| self.arrange(&tree).then_some(())) {
            Some(()) => {}
            None => self.arrange_default(),
        }
    }

    fn request(&mut self, request: Request) {
        match request {
            Request::Open { service, opening } => {
                let pane = self.focus();
                self.open_service(pane, service, opening);
            }
            Request::Follow(url) => self.follow(&url, false),
        }
    }

    fn arrange_default(&mut self) {
        let pane = self.focus();
        let first = self
            .services
            .iter()
            .find(|surface| {
                surface
                    .presences()
                    .iter()
                    .any(|presence| presence.account.is_some())
            })
            .map(|surface| surface.service().slug);
        match first {
            Some(service) => self.open_service(pane, service, Opening::Account(None)),
            None => self.show(pane, Shown::Start),
        }
    }

    pub(crate) fn arrange(&mut self, tree: &Tree<Opened>) -> bool {
        let mut workspace = (*self.workspace).clone();
        let Some(panes) = workspace.arrange(tree) else {
            return false;
        };
        let openings: Vec<(PaneId, Opened)> = panes
            .into_iter()
            .map(|(pane, opened)| (pane, opened.clone()))
            .collect();
        self.close_everything();
        self.workspace.set(workspace);
        for (pane, opened) in openings {
            let shown = match opened {
                Opened::Service { service, address } => {
                    let Some(service) =
                        self.surface(&service).map(|surface| surface.service().slug)
                    else {
                        self.panes.insert(pane, Pane::new(Shown::Start));
                        continue;
                    };
                    let opening = match address {
                        Some(address) => Opening::Address(address),
                        None => Opening::Account(None),
                    };
                    let view = ViewId::next();
                    if let Some(surface) = self.surface_mut(service) {
                        surface.open(view, opening);
                    }
                    Shown::Service { service, view }
                }
                Opened::Start => Shown::Start,
                Opened::Inbox => Shown::Inbox(None),
                Opened::Alerts => Shown::Alerts,
                Opened::Saved => Shown::Saved,
            };
            self.panes.insert(pane, Pane::new(shown));
        }
        self.reshaped();
        true
    }

    fn close_everything(&mut self) {
        let docked: Vec<PaneId> = self
            .panes
            .keys()
            .copied()
            .filter(|pane| !self.is_detached(*pane))
            .collect();
        for pane in docked {
            self.forget_pane(pane);
        }
    }

    fn close_view(&mut self, service: &str, view: ViewId) {
        if let Some(surface) = self.surface_mut(service) {
            surface.close(view);
        }
    }

    pub(crate) fn tree(&self) -> Tree<Opened> {
        self.workspace.tree().map(|pane| self.opened(*pane))
    }

    fn opened(&self, pane: PaneId) -> Opened {
        match self.shown(pane) {
            Shown::Service { service, view } => Opened::Service {
                service: service.to_owned(),
                address: self
                    .surface(service)
                    .and_then(|surface| surface.address(view)),
            },
            Shown::Inbox(_) => Opened::Inbox,
            Shown::Alerts => Opened::Alerts,
            Shown::Saved => Opened::Saved,
            Shown::Start => Opened::Start,
        }
    }

    pub(crate) fn save_soon(&mut self) {
        unscoped(|| {
            after_keyed(SAVING, SAVE_PAUSE, |social: &mut Social| {
                social.save_layouts();
                skip_view();
            });
        });
    }

    fn save_layouts(&mut self) {
        let tree = self.tree();
        self.layouts.remember(tree);
        if let Err(error) = self.layouts.save() {
            tracing::warn!("failed to save social layouts: {error}");
        }
    }

    pub(crate) fn show(&mut self, pane: PaneId, shown: Shown) {
        let Some(entry) = self.panes.get_mut(&pane) else {
            return;
        };
        if entry.shown() == &shown {
            return;
        }
        entry.trail.push(shown.clone());
        let evicted: Vec<(&'static str, ViewId)> = match entry.trail.len() > TRAIL {
            true => entry.trail.remove(0).view().into_iter().collect(),
            false => Vec::new(),
        };
        for (service, view) in evicted {
            self.close_view(service, view);
        }
        self.arrived(pane, &shown);
    }

    fn arrived(&mut self, pane: PaneId, shown: &Shown) {
        match shown {
            Shown::Alerts => self.see_alerts(),
            Shown::Saved => self.refresh_saves(),
            Shown::Start | Shown::Service { .. } | Shown::Inbox(_) => {}
        }
        self.focus_on(pane);
        self.reshaped();
        self.save_soon();
    }

    pub(crate) fn show_place(&mut self, shown: Shown) {
        let pane = self.focus();
        self.show(pane, shown);
    }

    pub(crate) fn open_service(&mut self, pane: PaneId, service: &'static str, opening: Opening) {
        let account = match &opening {
            Opening::Account(account) => account.clone(),
            Opening::Address(address) => address.account.clone(),
            Opening::Thread { .. } | Opening::SignIn => None,
        };
        if let Shown::Service {
            service: shown,
            view,
        } = self.shown(pane)
            && shown == service
            && !matches!(opening, Opening::SignIn | Opening::Thread { .. })
        {
            let same = self
                .surface(service)
                .and_then(|surface| surface.address(view))
                .is_none_or(|address| account.is_none() || address.account == account);
            if same {
                if let Some(surface) = self.surface_mut(service) {
                    surface.open(view, opening);
                }
                self.focus_on(pane);
                self.save_soon();
                return;
            }
        }
        let view = ViewId::next();
        if let Some(surface) = self.surface_mut(service) {
            surface.open(view, opening);
        }
        self.show(pane, Shown::Service { service, view });
    }

    pub(crate) fn open_address(&mut self, service: &'static str, address: Address, beside: bool) {
        let pane = self.placement(beside);
        self.open_service(pane, service, Opening::Address(address));
    }

    pub(crate) fn open_account(
        &mut self,
        service: &'static str,
        account: Option<String>,
        beside: bool,
    ) {
        let pane = self.placement(beside);
        self.open_service(pane, service, Opening::Account(account));
    }

    pub(crate) fn sign_in(&mut self, service: &'static str) {
        let pane = self.focus();
        self.open_service(pane, service, Opening::SignIn);
    }

    pub(crate) fn follow(&mut self, url: &str, beside: bool) {
        let claimed = self
            .services
            .iter()
            .find(|surface| surface.claims(url))
            .map(|surface| surface.service().slug);
        match claimed {
            Some(service) => self.open_address(service, Address::new(None, url), beside),
            None => {
                if let Err(error) = rikka_open::open(url) {
                    tracing::warn!("failed to open {url}: {error}");
                }
                skip_view();
            }
        }
    }

    pub(crate) fn placement(&mut self, beside: bool) -> PaneId {
        let focus = self.focus();
        if !beside {
            return focus;
        }
        if let Some(other) = self
            .focused_before
            .filter(|other| *other != focus && self.workspace.holds(*other))
            .or_else(|| {
                self.workspace
                    .panes()
                    .into_iter()
                    .find(|pane| *pane != focus)
            })
        {
            return other;
        }
        self.split(focus, Side::Right).unwrap_or(focus)
    }

    pub(crate) fn pick(
        &mut self,
        pane: PaneId,
        service: &'static str,
        account: String,
        id: String,
    ) {
        if let Shown::Inbox(Some(old)) = self.shown(pane) {
            if old.service == service && old.account == account && old.id == id {
                return;
            }
            self.close_view(old.service, old.view);
        }
        let view = ViewId::next();
        if let Some(surface) = self.surface_mut(service) {
            surface.open(
                view,
                Opening::Thread {
                    account: account.clone(),
                    id: id.clone(),
                },
            );
        }
        if let Some(entry) = self.panes.get_mut(&pane)
            && let Some(last) = entry.trail.last_mut()
        {
            *last = Shown::Inbox(Some(Pick {
                service,
                account,
                id,
                view,
            }));
        }
        self.focus_on(pane);
        self.reshaped();
    }

    pub(crate) fn can_go_back(&self, pane: PaneId) -> bool {
        let Some(entry) = self.panes.get(&pane) else {
            return false;
        };
        let inner = match entry.shown() {
            Shown::Service { service, view } => self
                .surface(service)
                .is_some_and(|surface| surface.can_go_back(*view)),
            _ => false,
        };
        inner || entry.trail.len() > 1
    }

    pub(crate) fn back(&mut self, pane: PaneId) {
        self.focus_on(pane);
        if let Shown::Service { service, view } = self.shown(pane)
            && self
                .surface(service)
                .is_some_and(|surface| surface.can_go_back(view))
        {
            if let Some(surface) = self.surface_mut(service) {
                surface.back(view);
            }
            self.save_soon();
            return;
        }
        let Some(entry) = self.panes.get_mut(&pane) else {
            return;
        };
        if entry.trail.len() < 2 {
            return;
        }
        let left = entry.trail.pop();
        let shown = entry.shown().clone();
        if let Some((service, view)) = left.as_ref().and_then(Shown::view) {
            self.close_view(service, view);
        }
        self.arrived(pane, &shown);
    }

    pub(crate) fn split(&mut self, pane: PaneId, side: Side) -> Option<PaneId> {
        let made = self.workspace.split(pane, side)?;
        with_animation(Motion::Standard, || {
            self.panes.insert(made, Pane::new(Shown::Start));
        });
        self.focused_before = Some(pane);
        self.reshaped();
        self.save_soon();
        Some(made)
    }

    pub(crate) fn split_from(&mut self, pane: PaneId, side: Side) {
        self.split(pane, side);
    }

    pub(crate) fn close_pane(&mut self, pane: PaneId) {
        motion::reshape();
        if !self.workspace.close(pane) {
            return;
        }
        self.forget_pane(pane);
        self.reshaped();
        self.save_soon();
    }

    pub(crate) fn forget_pane(&mut self, pane: PaneId) {
        self.satellite_sizes.remove(&pane);
        if let Some(closed) = self.panes.remove(&pane) {
            let views: Vec<(&'static str, ViewId)> = closed.views().collect();
            for (service, view) in views {
                self.close_view(service, view);
            }
        }
    }

    pub(crate) fn detach(&mut self, pane: PaneId) -> bool {
        motion::reshape();
        if !self.workspace.close(pane) {
            return false;
        }
        self.detached.insert(pane);
        self.reshaped();
        self.save_soon();
        true
    }

    pub(crate) fn is_detached(&self, pane: PaneId) -> bool {
        self.detached.contains(&pane)
    }

    pub(crate) fn satellite_shaped(&mut self, pane: PaneId, size: Size) {
        self.satellite_sizes.insert(pane, size);
        self.reshaped();
    }

    pub(crate) fn pane_title(&self, pane: PaneId) -> String {
        match self.shown(pane) {
            Shown::Service { service, view } => self
                .surface(service)
                .map(|surface| surface.title(view))
                .unwrap_or_default(),
            Shown::Inbox(Some(pick)) => self
                .surface(pick.service)
                .map(|surface| surface.title(pick.view))
                .unwrap_or_default(),
            Shown::Inbox(None) => tr!("social.places.inbox").to_string(),
            Shown::Alerts => tr!("social.places.alerts").to_string(),
            Shown::Saved => tr!("social.places.saved").to_string(),
            Shown::Start => tr!("social.places.start").to_string(),
        }
    }

    pub(crate) fn focus_on(&mut self, pane: PaneId) -> bool {
        let before = self.focus();
        if before == pane || !self.workspace.focus_on(pane) {
            return false;
        }
        self.focused_before = Some(before);
        true
    }

    pub(crate) fn pressed(&mut self, pane: PaneId) {
        if !self.focus_on(pane) {
            skip_view();
        }
    }

    pub(crate) fn move_focus(&mut self, direction: social_workspace::Direction) {
        let focus = self.focus();
        if let Some(next) = self.workspace.neighbour(focus, direction) {
            self.focus_on(next);
        }
    }

    pub(crate) fn set_ratio(&mut self, path: &[Half], ratio: f32) {
        self.workspace.set_ratio(path, ratio);
        self.reshaped();
        self.save_soon();
    }

    pub(crate) fn shaped(&mut self, shape: WindowShape) {
        self.size = shape.size;
        if !shape.fullscreen {
            for surface in &mut self.services {
                if surface.takes_over().is_some() {
                    surface.windowed();
                }
            }
        }
        self.reshaped();
    }

    pub(crate) fn reshaped(&mut self) {
        let width = (self.size.width - RAIL).max(0.0);
        let height = (self.size.height - CAPTION).max(0.0);
        let extents = self
            .workspace
            .extents(width, height, GUTTER)
            .into_iter()
            .chain(
                self.satellite_sizes
                    .iter()
                    .map(|(pane, size)| (*pane, size.width, size.height - CAPTION)),
            );
        let mut fitted: Vec<(&'static str, ViewId, Room)> = Vec::new();
        for (pane, width, height) in extents {
            let room = Size::new(width, (height - HEADER).max(0.0));
            if let Some(entry) = self.panes.get(&pane) {
                fitted.extend(entry.rooms(room));
            }
        }
        if let Some((service, view)) = self.takes_over() {
            fitted.push((service, view, Room::Shown(self.size)));
        }
        for (pane, size) in &self.satellite_sizes {
            if let Some((service, view)) = self.takes_over_in(*pane) {
                fitted.push((service, view, Room::Shown(*size)));
            }
        }
        for (service, view, room) in fitted {
            if let Some(surface) = self.surface_mut(service) {
                surface.arrange(view, room);
            }
        }
    }

    fn taking_over(&self) -> Option<(&'static str, ViewId)> {
        self.services.iter().find_map(|surface| {
            surface
                .takes_over()
                .map(|view| (surface.service().slug, view))
        })
    }

    fn pane_of(&self, service: &str, view: ViewId) -> Option<PaneId> {
        self.panes
            .iter()
            .find(|(_, entry)| entry.views().any(|held| held == (service, view)))
            .map(|(pane, _)| *pane)
    }

    pub(crate) fn takes_over(&self) -> Option<(&'static str, ViewId)> {
        self.taking_over().filter(|(service, view)| {
            self.pane_of(service, *view)
                .is_some_and(|pane| !self.is_detached(pane))
        })
    }

    pub(crate) fn takes_over_in(&self, pane: PaneId) -> Option<(&'static str, ViewId)> {
        self.taking_over()
            .filter(|(service, view)| self.pane_of(service, *view) == Some(pane))
    }

    pub(crate) fn focused(&mut self, focused: bool) {
        for surface in &mut self.services {
            surface.focused(focused);
        }
        skip_view();
    }

    pub(crate) fn toggle_quiet(&mut self) {
        let quiet = !*self.quiet;
        self.quiet.set(quiet);
        for surface in &mut self.services {
            surface.quiet(quiet);
        }
        self.layouts.set_quiet(quiet);
        self.save_soon();
    }

    pub(crate) fn forget_account(&mut self, service: &'static str, account: String) {
        if let Some(surface) = self.surface_mut(service) {
            surface.forget(&account);
        }
    }

    pub(crate) fn closing(&mut self) {
        self.close_satellites();
        self.save_layouts();
        for surface in &mut self.services {
            surface.closing();
        }
        request_window(WindowRequest::Close);
    }
}

impl std::fmt::Debug for Social {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Social")
            .field("panes", &self.panes.len())
            .finish_non_exhaustive()
    }
}
