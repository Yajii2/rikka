use rikka_types::Color;

use crate::legibility::{Ground, Polarity};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Light,
    Dark,
}

impl Variant {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    #[must_use]
    pub fn of_ground(ground: Color) -> Variant {
        match Ground::of(ground).polarity() {
            Polarity::Light => Self::Dark,
            Polarity::Dark => Self::Light,
        }
    }

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}
