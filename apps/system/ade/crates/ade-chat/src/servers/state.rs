use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ade_mcp::{Catalog, Hub, Place, Server, ServerStatus};
use ade_thread::Secret;
use rikka_dialog::{Chooser, ChooserResponse};

use crate::prelude::*;
use crate::servers::draft::{Draft, Fault, Kind};
use crate::servers::offered::Offered;
use crate::servers::trial::Trial;

const FOLLOW: &str = "chat.servers.follow";
const TRIAL: &str = "chat.servers.trial";
const SIGNING: &str = "chat.servers.signing";

#[derive(State)]
pub struct Servers {
    hub: Hub,
    scope: usize,
    catalogs: Vec<Result<Catalog, String>>,
    standings: Vec<ServerStatus>,
    troubles: Vec<String>,
    drafts: Vec<Option<Draft>>,
    unfolded: BTreeSet<(String, Offered)>,
    entering: BTreeMap<(String, String), TextDocument>,
    trouble: Option<String>,
}

#[derive(Default)]
struct Keyring {
    kept: Option<(String, Vec<(String, Secret)>)>,
    copied: Option<Copied>,
}

struct Copied {
    from: String,
    to: String,
    names: Vec<String>,
}

struct Saving {
    place: String,
    catalog: Catalog,
    released: Vec<String>,
}

impl Servers {
    #[must_use]
    pub fn new(hub: Hub) -> Servers {
        let places = hub.places().len();
        let mut servers = Servers {
            hub,
            scope: 0,
            catalogs: Vec::new(),
            standings: Vec::new(),
            troubles: Vec::new(),
            drafts: (0..places).map(|_| None).collect(),
            unfolded: BTreeSet::new(),
            entering: BTreeMap::new(),
            trouble: None,
        };
        servers.reread();
        servers
    }

    #[must_use]
    pub fn hub(&self) -> &Hub {
        &self.hub
    }

    pub fn follow(&mut self) {
        self.reread();
        stream_keyed(
            FOLLOW,
            self.hub.changes(),
            |servers: &mut Servers, (): ()| {
                servers.reread();
            },
        );
    }

    pub(crate) fn reread(&mut self) {
        self.catalogs = self
            .hub
            .places()
            .iter()
            .map(|place| {
                self.hub
                    .catalog(place.name())
                    .map_err(|error| error.to_string())
            })
            .collect();
        self.standings = self.hub.statuses();
        self.troubles = self.hub.errors();
        let wanted: BTreeSet<(String, String)> = self
            .standings
            .iter()
            .flat_map(|standing| {
                standing
                    .wanted_secrets()
                    .iter()
                    .map(|name| (standing.server().to_owned(), name.clone()))
            })
            .collect();
        self.entering.retain(|key, _| wanted.contains(key));
        for key in wanted {
            self.entering
                .entry(key)
                .or_insert_with(|| TextDocument::new(""));
        }
    }

    pub(crate) fn entering(&self, server: &str, name: &str) -> Option<&TextDocument> {
        self.entering.get(&(server.to_owned(), name.to_owned()))
    }

    pub(crate) fn places(&self) -> &[Place] {
        self.hub.places()
    }

    pub(crate) fn scope(&self) -> usize {
        self.scope
    }

    pub(crate) fn place(&self) -> &Place {
        &self.hub.places()[self.scope]
    }

    pub(crate) fn declared(&self) -> Result<&Catalog, &str> {
        self.declared_at(self.scope)
    }

    fn declared_at(&self, scope: usize) -> Result<&Catalog, &str> {
        match self.catalogs.get(scope) {
            Some(Ok(catalog)) => Ok(catalog),
            Some(Err(trouble)) => Err(trouble),
            None => Err(""),
        }
    }

    pub(crate) fn standing(&self, server: &str) -> Option<&ServerStatus> {
        self.standings
            .iter()
            .find(|standing| standing.server() == server)
    }

    pub(crate) fn troubles(&self) -> impl Iterator<Item = &str> {
        self.troubles
            .iter()
            .chain(&self.trouble)
            .map(String::as_str)
    }

    pub(crate) fn is_drafting(&self) -> bool {
        self.draft().is_some()
    }

    pub(crate) fn is_unfolded(&self, name: &str, offered: Offered) -> bool {
        self.unfolded.contains(&(name.to_owned(), offered))
    }

    fn fold(&mut self, name: &str) {
        self.unfolded.retain(|(unfolded, _)| unfolded != name);
    }

    pub(crate) fn is_signing_in(&self, name: &str) -> bool {
        self.hub.is_signing_in(name)
    }

    pub(crate) fn is_signed_in(&self, name: &str) -> bool {
        self.hub.is_signed_in(name)
    }

    pub(crate) fn carriable(&self, name: &str) -> Vec<usize> {
        (0..self.places().len())
            .filter(|at| *at != self.scope)
            .filter(|at| {
                self.declared_at(*at)
                    .is_ok_and(|catalog| catalog.get(name).is_none())
            })
            .collect()
    }

    pub(crate) fn draft(&self) -> Option<&Draft> {
        self.drafts.get(self.scope)?.as_ref()
    }

    pub(crate) fn checked(&self) -> Option<Result<Server, Fault>> {
        let draft = self.draft()?;
        Some(draft.server().and_then(|server| {
            let renamed = draft.was() != Some(server.name());
            let in_use = self
                .declared()
                .is_ok_and(|catalog| catalog.get(server.name()).is_some());
            match renamed && in_use {
                true => Err(Fault::Taken),
                false => Ok(server),
            }
        }))
    }

    pub(crate) fn look(&mut self, scope: usize) {
        if scope < self.places().len() {
            self.scope = scope;
        }
    }

    pub(crate) fn add(&mut self) {
        if let Some(slot) = self.drafts.get_mut(self.scope) {
            motion::reshape();
            slot.get_or_insert_with(Draft::blank);
        }
    }

    pub(crate) fn edit(&mut self, name: &str) {
        let Some(server) = self
            .declared()
            .ok()
            .and_then(|catalog| catalog.get(name))
            .cloned()
        else {
            return;
        };
        if let Some(slot) = self.drafts.get_mut(self.scope) {
            motion::reshape();
            *slot = Some(Draft::from_server(&server));
        }
    }

    pub(crate) fn dismiss(&mut self) {
        if let Some(slot) = self.drafts.get_mut(self.scope) {
            motion::reshape();
            *slot = None;
        }
        cancel((TRIAL, self.scope));
    }

    pub(crate) fn edited(&mut self) {
        self.alter(Draft::changed);
    }

    pub(crate) fn choose(&mut self, kind: Kind) {
        motion::reshape();
        self.alter(|draft| draft.choose(kind));
    }

    pub(crate) fn add_pair(&mut self) {
        motion::reshape();
        self.alter(Draft::add_pair);
    }

    pub(crate) fn drop_pair(&mut self, at: usize) {
        motion::reshape();
        self.alter(|draft| draft.drop_pair(at));
    }

    pub(crate) fn toggle_pair(&mut self, at: usize) {
        self.alter(|draft| draft.toggle_pair(at));
    }

    pub(crate) fn toggle_secret(&mut self) {
        self.alter(Draft::toggle_secret);
    }

    pub(crate) fn toggle_kept(&mut self, at: usize) {
        self.alter(|draft| draft.toggle_kept(at));
    }

    pub(crate) fn enter_secrets(&mut self, server: &str) {
        let Some(place) = self
            .standing(server)
            .and_then(ServerStatus::place)
            .map(str::to_owned)
        else {
            return;
        };
        let entered: Vec<(String, Secret)> = self
            .entering
            .iter()
            .filter(|((named, _), value)| named == server && !value.text().trim().is_empty())
            .map(|((_, name), value)| {
                let secret = Secret::new(value.text().trim());
                value.set_text("");
                (name.clone(), secret)
            })
            .collect();
        if entered.is_empty() {
            return;
        }
        let hub = self.hub.clone();
        spawn(
            async move {
                hub.keep_secrets(&place, entered)
                    .await
                    .map_err(|error| error.to_string())
            },
            |servers: &mut Servers, kept: Result<(), String>| servers.landed(kept),
        );
    }

    pub(crate) fn unfold_advanced(&mut self) {
        motion::reshape();
        self.alter(Draft::unfold_advanced);
    }

    pub(crate) fn browse(&mut self) {
        let scope = self.scope;
        let title = tr!("chat.servers.folder-choose").to_string();
        let accept = tr!("chat.servers.folder-accept").to_string();
        let parent = window_identifier();
        spawn_blocking(
            move || pick_folder(&title, &accept, parent),
            move |servers: &mut Servers, chosen_folder: Option<PathBuf>| match (
                chosen_folder,
                servers.drafts.get_mut(scope).and_then(Option::as_mut),
            ) {
                (Some(folder), Some(draft)) => draft.locate(&folder.display().to_string()),
                _ => skip_view(),
            },
        );
    }

    pub(crate) fn try_out(&mut self) {
        let scope = self.scope;
        let hub = self.hub.clone();
        let place = self.place().name().to_owned();
        let Some(draft) = self.drafts.get_mut(scope).and_then(Option::as_mut) else {
            return;
        };
        let Ok(server) = draft.server() else {
            return;
        };
        let secrets = draft.secrets();
        draft.tried(Trial::Trying(server.clone()));
        spawn_keyed(
            (TRIAL, scope),
            Trial::run(hub, server.clone(), place, secrets),
            move |servers: &mut Servers, trial: Trial| servers.tried(scope, &server, trial),
        );
    }

    fn tried(&mut self, scope: usize, server: &Server, trial: Trial) {
        let Some(draft) = self.drafts.get_mut(scope).and_then(Option::as_mut) else {
            skip_view();
            return;
        };
        match draft.trial() {
            Trial::Trying(tested) if tested == server => draft.tried(trial),
            _ => skip_view(),
        }
    }

    pub(crate) fn keep(&mut self) {
        let Some(Ok(server)) = self.checked() else {
            return;
        };
        let was = self.draft().and_then(Draft::was).map(str::to_owned);
        let kept = self.draft().map(Draft::secrets).unwrap_or_default();
        if let Some(was) = &was {
            self.fold(was);
        }
        let Some(saving) = self.rewrite(self.scope, |catalog| {
            if let Some(was) = &was {
                catalog.remove(was);
            }
            catalog.insert(server);
        }) else {
            return;
        };
        let keyring = Keyring {
            kept: Some((saving.place.clone(), kept)),
            copied: None,
        };
        self.save(vec![saving], keyring);
        self.dismiss();
    }

    pub(crate) fn enable(&mut self, name: &str, on: bool) {
        let saving = self.rewrite(self.scope, |catalog| {
            if let Some(server) = catalog.get(name).cloned() {
                catalog.insert(server.with_disabled(!on));
            }
        });
        self.save(saving.into_iter().collect(), Keyring::default());
    }

    pub(crate) fn remove(&mut self, name: &str) {
        self.fold(name);
        motion::reshape();
        let saving = self.rewrite(self.scope, |catalog| {
            catalog.remove(name);
        });
        self.save(saving.into_iter().collect(), Keyring::default());
    }

    pub(crate) fn carry(&mut self, name: &str, to: usize, moving: bool) {
        if !self.carriable(name).contains(&to) {
            return;
        }
        let Some(server) = self
            .declared()
            .ok()
            .and_then(|catalog| catalog.get(name))
            .cloned()
        else {
            return;
        };
        let names: Vec<String> = server.secret_names().into_iter().collect();
        let Some(arrival) = self.rewrite(to, |there| there.insert(server)) else {
            return;
        };
        let copied = (!names.is_empty()).then(|| Copied {
            from: self.place().name().to_owned(),
            to: arrival.place.clone(),
            names,
        });
        let mut savings = vec![arrival];
        if moving {
            self.fold(name);
            motion::reshape();
            savings.extend(self.rewrite(self.scope, |catalog| {
                catalog.remove(name);
            }));
        }
        self.save(savings, Keyring { kept: None, copied });
    }

    pub(crate) fn sign_in(&mut self, name: &str) {
        let hub = self.hub.clone();
        let server = name.to_owned();
        spawn_keyed(
            (SIGNING, name),
            async move {
                hub.sign_in(&server)
                    .await
                    .map_err(|error| error.to_string())
            },
            |servers: &mut Servers, signed: Result<(), String>| servers.landed(signed),
        );
        self.reread();
    }

    pub(crate) fn sign_out(&mut self, name: &str) {
        let hub = self.hub.clone();
        let server = name.to_owned();
        spawn(
            async move {
                hub.sign_out(&server)
                    .await
                    .map_err(|error| error.to_string())
            },
            |servers: &mut Servers, signed: Result<(), String>| servers.landed(signed),
        );
    }

    pub(crate) fn reconnect(&mut self, name: &str) {
        let hub = self.hub.clone();
        let server = name.to_owned();
        spawn(
            async move {
                hub.reconnect(&server)
                    .await
                    .map_err(|error| error.to_string())
            },
            |servers: &mut Servers, done: Result<(), String>| servers.landed(done),
        );
    }

    pub(crate) fn unfold(&mut self, name: &str, offered: Offered) {
        let key = (name.to_owned(), offered);
        motion::reshape();
        if !self.unfolded.remove(&key) {
            self.unfolded.insert(key);
        }
    }

    fn alter(&mut self, change: impl FnOnce(&mut Draft)) {
        let scope = self.scope;
        let Some(draft) = self.drafts.get_mut(scope).and_then(Option::as_mut) else {
            return;
        };
        let trying = draft.trial().is_trying();
        change(draft);
        if trying && !draft.trial().is_trying() {
            cancel((TRIAL, scope));
        }
    }

    fn rewrite(&mut self, scope: usize, edit: impl FnOnce(&mut Catalog)) -> Option<Saving> {
        let mut catalog = self.declared_at(scope).ok()?.clone();
        let referenced_before = referenced(&catalog);
        edit(&mut catalog);
        let released = referenced_before
            .difference(&referenced(&catalog))
            .cloned()
            .collect();
        self.trouble = None;
        if let Some(slot) = self.catalogs.get_mut(scope) {
            *slot = Ok(catalog.clone());
        }
        Some(Saving {
            place: self.places()[scope].name().to_owned(),
            catalog,
            released,
        })
    }

    fn save(&mut self, savings: Vec<Saving>, keyring: Keyring) {
        if savings.is_empty() {
            return;
        }
        let hub = self.hub.clone();
        spawn(
            async move {
                for saving in &savings {
                    hub.save_catalog(&saving.place, saving.catalog.clone())
                        .await?;
                }
                if let Some(copied) = keyring.copied {
                    hub.copy_secrets(&copied.from, &copied.to, copied.names)
                        .await?;
                }
                if let Some((place, kept)) = keyring.kept.filter(|(_, kept)| !kept.is_empty()) {
                    hub.keep_secrets(&place, kept).await?;
                }
                for saving in savings {
                    if !saving.released.is_empty() {
                        hub.forget_secrets(&saving.place, saving.released).await?;
                    }
                }
                Ok::<(), ade_mcp::Error>(())
            },
            |servers: &mut Servers, result: Result<(), ade_mcp::Error>| {
                servers.landed(result.map_err(|error| error.to_string()));
            },
        );
    }

    fn landed(&mut self, done: Result<(), String>) {
        self.trouble = done.err();
        self.reread();
    }
}

fn referenced(catalog: &Catalog) -> BTreeSet<String> {
    catalog
        .servers()
        .iter()
        .flat_map(Server::secret_names)
        .collect()
}

fn pick_folder(title: &str, accept: &str, parent: Option<WindowIdentifier>) -> Option<PathBuf> {
    match Chooser::open(title)
        .parent(parent)
        .accept_label(accept)
        .directory(true)
        .run()
    {
        Ok(ChooserResponse::Files(picked)) => picked.into_iter().next(),
        Ok(ChooserResponse::Cancelled) => None,
        Err(error) => {
            tracing::warn!("folder picker failed: {error}");
            None
        }
    }
}

impl std::fmt::Debug for Servers {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Servers")
            .field("hub", &self.hub)
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}
