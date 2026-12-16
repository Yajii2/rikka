use rikka_app::prelude::*;
use rikka_format::{RelativeTime, time_ago};

pub(crate) fn ago(at_ms: i64) -> Option<Label> {
    let at_ms = u64::try_from(at_ms).ok().filter(|at_ms| *at_ms > 0)?;
    let count = |count: u64| i64::try_from(count).unwrap_or(i64::MAX);
    Some(match time_ago(at_ms) {
        None => tr!("social.time.now"),
        Some(RelativeTime::Minutes(minutes)) => {
            tr!("social.time.minutes", count = count(minutes))
        }
        Some(RelativeTime::Hours(hours)) => tr!("social.time.hours", count = count(hours)),
        Some(RelativeTime::Days(days)) => tr!("social.time.days", count = count(days)),
    })
}
