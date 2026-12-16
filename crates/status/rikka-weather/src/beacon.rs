use std::time::SystemTime;

use rikka_location::Fix;
use serde::{Deserialize, Serialize};

use crate::place::Locator;

pub(crate) const GEOLOCATE: &str = "https://api.beacondb.net/v1/geolocate";

const IP_ATTRIBUTION: &str = "IP geolocation by DB-IP";

const IP_FALLBACK: &str = "ipf";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Request {
    consider_ip: bool,
}

pub(crate) const BY_ADDRESS: Request = Request { consider_ip: true };

#[derive(Debug, Deserialize)]
pub(crate) struct Answer {
    location: Coordinates,
    accuracy: f64,
    #[serde(default)]
    fallback: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Coordinates {
    lat: f64,
    lng: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Estimate {
    pub(crate) fix: Fix,
    pub(crate) by_ip: bool,
}

impl Locator {
    pub(crate) fn credit(self) -> Option<&'static str> {
        (self == Locator::Address { by_ip: true }).then_some(IP_ATTRIBUTION)
    }
}

impl Answer {
    pub(crate) fn into_estimate(self) -> Option<Estimate> {
        let Coordinates { lat, lng } = self.location;
        let valid = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lng);
        valid.then(|| Estimate {
            fix: Fix {
                latitude: lat,
                longitude: lng,
                accuracy: self.accuracy,
                altitude: None,
                description: None,
                at: SystemTime::now(),
            },
            by_ip: self.fallback.as_deref() == Some(IP_FALLBACK),
        })
    }
}
