use std::time::{Duration, SystemTime};

use icu_calendar::{Date, Iso};
use icu_time::{DateTime, Time};
use jiff::Timestamp;
use jiff::tz::TimeZone;

pub(crate) fn local(at: SystemTime) -> Option<DateTime<Iso>> {
    let millis = unix_millis(at)?;
    let civil = Timestamp::from_millisecond(millis)
        .ok()?
        .to_zoned_datetime(TimeZone::system())
        .datetime();
    let date = Date::try_new_iso(
        i32::from(civil.year()),
        u8::try_from(civil.month()).ok()?,
        u8::try_from(civil.day()).ok()?,
    )
    .ok()?;
    let time = Time::try_new(
        u8::try_from(civil.hour()).ok()?,
        u8::try_from(civil.minute()).ok()?,
        u8::try_from(civil.second()).ok()?,
        u32::try_from(civil.subsec_nanosecond()).ok()?,
    )
    .ok()?;
    Some(DateTime { date, time })
}

pub(crate) fn unix_millis(at: SystemTime) -> Option<i64> {
    match at.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_millis()).ok(),
        Err(before) => i64::try_from(before.duration().as_millis())
            .ok()
            .map(i64::wrapping_neg),
    }
}

/// The moment `millis` milliseconds after 1970-01-01 UTC, if the platform can represent it.
pub fn from_unix_millis(millis: i64) -> Option<SystemTime> {
    let offset = Duration::from_millis(millis.unsigned_abs());
    match millis < 0 {
        true => SystemTime::UNIX_EPOCH.checked_sub(offset),
        false => SystemTime::UNIX_EPOCH.checked_add(offset),
    }
}

pub(crate) fn seconds_between(at: SystemTime, now: SystemTime) -> f64 {
    match at.duration_since(now) {
        Ok(ahead) => ahead.as_secs_f64(),
        Err(behind) => -behind.duration().as_secs_f64(),
    }
}
