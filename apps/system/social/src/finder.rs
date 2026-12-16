use std::time::Duration;

use futures_util::stream::FuturesUnordered;
use rikka_app::prelude::*;
use social_kit::Found;

use crate::social::Social;

const SEARCH: &str = "social-search";
const SEARCHING: &str = "social-searching";
const SEARCH_PAUSE: Duration = Duration::from_millis(250);

#[derive(State)]
pub(crate) struct Finder {
    open: Tracked<bool>,
    #[untracked]
    field: TextDocument,
    query: Tracked<String>,
    remote: Tracked<Vec<Found>>,
    chosen: Tracked<usize>,
}

impl Finder {
    pub(crate) fn new() -> Finder {
        Finder {
            open: Tracked::new(false),
            field: TextDocument::new(""),
            query: Tracked::new(String::new()),
            remote: Tracked::new(Vec::new()),
            chosen: Tracked::new(0),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        *self.open
    }

    pub(crate) fn field(&self) -> &TextDocument {
        &self.field
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    pub(crate) fn chosen(&self) -> usize {
        *self.chosen
    }

    pub(crate) fn close(&mut self) {
        cancel(SEARCH);
        cancel(SEARCHING);
        self.open.set(false);
    }

    pub(crate) fn step(&mut self, by: isize, count: usize) {
        if count == 0 {
            return;
        }
        let next = (*self.chosen as isize + by).rem_euclid(count as isize) as usize;
        self.chosen.set(next);
    }
}

impl std::fmt::Debug for Finder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Finder")
            .field("open", &*self.open)
            .finish_non_exhaustive()
    }
}

impl Social {
    pub(crate) fn toggle_finder(&mut self) {
        if self.finder.is_open() {
            self.finder.close();
            return;
        }
        self.finder.field.clear();
        self.finder.query.set(String::new());
        self.finder.remote.set(Vec::new());
        self.finder.chosen.set(0);
        self.finder.open.set(true);
    }

    pub(crate) fn found(&self) -> Vec<Found> {
        let query = self.finder.query();
        if query.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<Found> = self
            .services
            .iter()
            .flat_map(|surface| surface.find(query))
            .collect();
        for remote in self.finder.remote.iter() {
            if !found
                .iter()
                .any(|known| known.address.url == remote.address.url)
            {
                found.push(remote.clone());
            }
        }
        found
    }

    pub(crate) fn finder_typed(&mut self) {
        let query = self.finder.field.text().trim().to_owned();
        if query == *self.finder.query {
            skip_view();
            return;
        }
        self.finder.query.set(query.clone());
        self.finder.chosen.set(0);
        self.finder.remote.set(Vec::new());
        cancel(SEARCHING);
        if query.is_empty() {
            cancel(SEARCH);
            return;
        }
        after_keyed(SEARCH, SEARCH_PAUSE, move |social: &mut Social| {
            social.search_remote(query.clone());
        });
    }

    fn search_remote(&mut self, query: String) {
        skip_view();
        let searching: FuturesUnordered<social_surface::Searching> = self
            .services
            .iter()
            .flat_map(|surface| surface.search(&query))
            .collect();
        stream_keyed(
            SEARCHING,
            searching,
            move |social: &mut Social, found: Vec<Found>| {
                if *social.finder.query != query {
                    skip_view();
                    return;
                }
                social.finder.remote.extend(found);
            },
        );
    }

    pub(crate) fn choose_found(&mut self, found: &Found, beside: bool) {
        self.finder.close();
        if let Some(service) = self.slug(found.service) {
            self.open_address(service, found.address.clone(), beside);
        }
    }
}
