use rikka_settings::session::weather::{DOMAIN, PLACE, PLACES};
use rikka_weather::Place;

use crate::domain::{Domain, domain_page};
use crate::page::Page;
use crate::pending::Pending;
use crate::place_search::{PlacePicking, PlaceSearch, Wording};
use crate::session::Session;

const SEARCH: &str = "settings-weather-search";
const WORDING: Wording = Wording {
    pick: "settings.weather.add",
    held: "settings.weather.added",
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Listed {
    pub(crate) place: Place,
    pub(crate) saved_at: Option<usize>,
}

pub(crate) struct WeatherPage {
    domain: Domain,
    search: PlaceSearch,
}

impl Page for WeatherPage {
    fn opened(&mut self, _: &Pending, session: &Session) {
        self.domain.open::<Self>(session);
        self.search.opened::<Self>();
    }

    fn closed(&mut self) {
        self.search.closed();
    }
}

domain_page!(WeatherPage);

impl PlacePicking for WeatherPage {
    fn place_search(&self) -> &PlaceSearch {
        &self.search
    }

    fn place_search_mut(&mut self) -> &mut PlaceSearch {
        &mut self.search
    }

    fn holds(&self, place: &Place) -> bool {
        self.saved().iter().any(|kept| kept.same_spot(place))
    }

    fn pick(&mut self, place: Place) {
        self.choose(Some(&place));
        self.keep(place);
        self.search.clear();
    }
}

impl WeatherPage {
    pub(crate) fn new() -> Self {
        Self {
            domain: Domain::new(DOMAIN),
            search: PlaceSearch::new(SEARCH, WORDING),
        }
    }

    pub(crate) fn chosen(&self) -> Option<Place> {
        self.domain
            .get::<serde_json::Value>(PLACE)
            .and_then(Place::from_setting)
    }

    pub(crate) fn is_chosen(&self, place: &Place) -> bool {
        self.chosen().is_some_and(|chosen| chosen.same_spot(place))
    }

    pub(crate) fn saved(&self) -> Vec<Place> {
        self.domain
            .get::<Vec<serde_json::Value>>(PLACES)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Place::from_setting)
            .collect()
    }

    pub(crate) fn listed(&self) -> Vec<Listed> {
        let mut listed: Vec<Listed> = self
            .saved()
            .into_iter()
            .enumerate()
            .map(|(at, place)| Listed {
                place,
                saved_at: Some(at),
            })
            .collect();
        if let Some(current) = self.chosen()
            && !listed.iter().any(|row| row.place.same_spot(&current))
        {
            listed.insert(
                0,
                Listed {
                    place: current,
                    saved_at: None,
                },
            );
        }
        listed
    }

    pub(crate) fn choose(&mut self, place: Option<&Place>) {
        match place {
            Some(place) => self.domain.set(PLACE, place),
            None => self.domain.reset(PLACE),
        }
    }

    pub(crate) fn keep(&mut self, place: Place) {
        let mut saved = self.saved();
        if !saved.iter().any(|kept| kept.same_spot(&place)) {
            saved.push(place);
            self.write(&saved);
        }
    }

    pub(crate) fn remove(&mut self, place: &Place) {
        let mut saved = self.saved();
        let at = saved.iter().position(|kept| kept.same_spot(place));
        if let Some(at) = at {
            saved.remove(at);
            self.write(&saved);
        }
        if self.is_chosen(place) {
            let next = at.and_then(|at| saved.get(at)).or(saved.last()).cloned();
            self.choose(next.as_ref());
        }
    }

    pub(crate) fn shift(&mut self, at: usize, later: bool) {
        let mut saved = self.saved();
        let to = match later {
            true => at + 1,
            false => at.wrapping_sub(1),
        };
        if at < saved.len() && to < saved.len() {
            saved.swap(at, to);
            self.write(&saved);
        }
    }

    fn write(&mut self, saved: &[Place]) {
        match saved.is_empty() {
            true => self.domain.reset(PLACES),
            false => self.domain.set(PLACES, saved),
        }
    }
}

impl std::fmt::Debug for WeatherPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WeatherPage")
            .field("search", &self.search)
            .finish_non_exhaustive()
    }
}
