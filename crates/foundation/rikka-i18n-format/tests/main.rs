mod messages;
mod moments;
mod numbers;
mod regions;
mod words;

use std::time::{Duration, SystemTime};

use rikka_i18n_format::Formats;

pub fn formats(tag: &str) -> Formats {
    Formats::new(tag).expect("compiled data covers every locale")
}

/// 2024-03-14 12:00 UTC: the same calendar day in every time zone the test may run in.
pub fn pi_day_noon() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_710_417_600)
}
