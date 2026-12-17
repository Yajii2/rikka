use futures_util::Stream;
use rikka_seam::{SeamClient, Version};
use serde::{Deserialize, Serialize};

use crate::protocol::Protocol;

pub const PROTOCOL: Protocol = Protocol::new("rikka.night-light", Version::new(2, 0));
pub const CAPABILITY: &str = PROTOCOL.capability();
pub const VERSION: Version = PROTOCOL.version();

pub const STATE: &str = "state";
pub const CHANGED: &str = "changed";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Status {
    pub kelvin: u32,
    pub night: Option<Night>,
    pub sun: SunPlace,
    pub untinted: Vec<String>,
}

/// Where sunset and sunrise are reckoned for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SunPlace {
    /// The place the person chose.
    Chosen,
    /// The principal city of this time zone, by its IANA name.
    Zone(String),
    /// Neither is known, so the custom times stand in.
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Night {
    pub starts: i64,
    pub ends: i64,
}

pub fn statuses(seam: &SeamClient) -> impl Stream<Item = Status> + Send + 'static {
    PROTOCOL.states(seam, CHANGED, STATE)
}
