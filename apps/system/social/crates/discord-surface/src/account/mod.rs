mod marks;
mod navigation;
mod reading;

use discord_client::{Client, Link};
use discord_core::{Account, Area, Store, Update, Updates};

use marks::Marks;
pub(crate) use navigation::{Location, Navigation, Scope};

pub(crate) struct LinkedAccount {
    key: String,
    account: Account,
    client: Client,
    store: Store,
    marks: Marks,
}

impl LinkedAccount {
    pub(crate) fn new(key: &str, link: Link) -> (LinkedAccount, Updates) {
        let linked = LinkedAccount {
            key: key.to_owned(),
            account: link.account,
            client: link.client,
            store: Store::default(),
            marks: Marks::default(),
        };
        (linked, link.updates)
    }

    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn account(&self) -> &Account {
        &self.account
    }

    pub(crate) fn client(&self) -> &Client {
        &self.client
    }

    pub(crate) fn describe(&mut self, account: Account) {
        self.account = account;
    }

    pub(crate) fn apply(&mut self, update: Update) -> Vec<Area> {
        self.change(|store| store.apply(update))
    }

    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Store) -> Vec<Area>) -> Vec<Area> {
        let areas = change(&mut self.store);
        self.marks.invalidate(&areas);
        for area in &areas {
            if let Area::Channel(channel) = area
                && self.store.channel(channel).is_none()
            {
                self.marks.forget(channel);
            }
        }
        areas
    }
}

impl std::fmt::Debug for LinkedAccount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LinkedAccount")
            .field("key", &self.key)
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}
