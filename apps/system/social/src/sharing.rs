use rikka_app::prelude::*;
use social_kit::{ShareTarget, SharedLink};
use social_workspace::PaneId;

use crate::social::{Shown, Social};

#[derive(State)]
pub(crate) struct Sharing {
    shared: Tracked<Option<SharedLink>>,
    #[untracked]
    field: TextDocument,
    query: Tracked<String>,
}

impl Sharing {
    pub(crate) fn new() -> Sharing {
        Sharing {
            shared: Tracked::new(None),
            field: TextDocument::new(""),
            query: Tracked::new(String::new()),
        }
    }

    pub(crate) fn shared(&self) -> Option<&SharedLink> {
        self.shared.as_ref()
    }

    pub(crate) fn field(&self) -> &TextDocument {
        &self.field
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    pub(crate) fn close(&mut self) {
        self.shared.set(None);
    }

    pub(crate) fn typed(&mut self) {
        let query = self.field.text().trim().to_lowercase();
        self.query.set(query);
    }
}

impl std::fmt::Debug for Sharing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Sharing")
            .field("shared", &*self.shared)
            .finish_non_exhaustive()
    }
}

impl Social {
    pub(crate) fn shareable(&self, pane: PaneId) -> Option<SharedLink> {
        let (service, view) = match self.shown(pane) {
            Shown::Service { service, view } => (service, view),
            Shown::Inbox(Some(pick)) => (pick.service, pick.view),
            Shown::Start | Shown::Inbox(None) | Shown::Alerts | Shown::Saved => return None,
        };
        let surface = self.surface(service)?;
        let address = surface.address(view)?;
        Some(SharedLink {
            url: address.url,
            title: surface.title(view),
        })
    }

    pub(crate) fn open_share(&mut self, pane: PaneId) {
        let Some(shared) = self.shareable(pane) else {
            return;
        };
        self.sharing.field.clear();
        self.sharing.query.set(String::new());
        self.sharing.shared.set(Some(shared));
    }

    pub(crate) fn share_targets(&self) -> Vec<ShareTarget> {
        let query = self.sharing.query();
        self.services
            .iter()
            .flat_map(|surface| surface.share_targets())
            .filter(|target| {
                query.is_empty()
                    || target.title.to_lowercase().contains(query)
                    || target.detail.to_lowercase().contains(query)
            })
            .collect()
    }

    pub(crate) fn copy_shared(&mut self) {
        if let Some(shared) = self.sharing.shared() {
            rikka_ui::clipboard::set_text(&shared.url);
        }
        self.sharing.close();
    }

    pub(crate) fn share_with(&mut self, target: &ShareTarget) {
        let Some(shared) = self.sharing.shared().cloned() else {
            return;
        };
        self.sharing.close();
        let Some(service) = self.slug(target.service) else {
            return;
        };
        let opening = self
            .services
            .iter_mut()
            .find(|surface| surface.service().slug == service)
            .and_then(|surface| surface.share(target, &shared));
        if let Some(opening) = opening {
            let pane = self.placement(true);
            self.open_service(pane, service, opening);
        }
    }
}
