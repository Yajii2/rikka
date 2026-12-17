use std::collections::HashMap;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use rikka_tzdata::{Country, Tzdata};

const UNIVERSAL: &str = "UTC";

#[derive(Clone, Debug)]
pub(crate) struct Zone {
    pub(crate) name: String,
    pub(crate) city: String,
    pub(crate) country: Option<String>,
    zone: TimeZone,
    search: String,
}

impl Zone {
    pub(crate) fn named(name: &str) -> Option<Zone> {
        Zone::placed(name, None)
    }

    fn placed(name: &str, country: Option<String>) -> Option<Zone> {
        let zone = TimeZone::get(name).ok()?;
        let city = name.rsplit('/').next().unwrap_or(name).replace('_', " ");
        let search = [name, city.as_str(), country.as_deref().unwrap_or_default()]
            .join("\n")
            .to_lowercase();
        Some(Zone {
            name: name.to_owned(),
            city,
            country,
            zone,
            search,
        })
    }

    pub(crate) fn offset(&self, at: Timestamp) -> String {
        let seconds = self.zone.to_offset(at).seconds();
        let sign = if seconds < 0 { '-' } else { '+' };
        let seconds = seconds.unsigned_abs();
        format!("UTC{sign}{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
    }

    pub(crate) fn clock(&self, at: Timestamp) -> String {
        let local = at.to_zoned_datetime(self.zone.clone());
        format!("{:02}:{:02}", local.hour(), local.minute())
    }

    pub(crate) fn matches(&self, query: &str) -> bool {
        self.search.contains(query)
    }
}

pub(crate) fn installed() -> Vec<Zone> {
    let Some(tzdata) = Tzdata::find() else {
        return Vec::new();
    };
    let countries: HashMap<String, String> = tzdata
        .countries()
        .into_iter()
        .map(|Country { code, name }| (code, name))
        .collect();
    let mut zones: Vec<Zone> = tzdata
        .zones()
        .into_iter()
        .filter_map(|zone| Zone::placed(&zone.name, countries.get(&zone.country).cloned()))
        .chain(Zone::named(UNIVERSAL))
        .collect();
    zones.sort_by(|left, right| left.name.cmp(&right.name));
    zones.dedup_by(|left, right| left.name == right.name);
    zones
}
