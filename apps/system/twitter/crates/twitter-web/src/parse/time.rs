use jiff::Timestamp;
use jiff::fmt::strtime;

pub(crate) fn legacy_time(text: &str) -> Option<Timestamp> {
    strtime::parse("%a %b %d %H:%M:%S %z %Y", text)
        .ok()?
        .to_timestamp()
        .ok()
}

pub(crate) fn millis(value: u64) -> Option<Timestamp> {
    Timestamp::from_millisecond(i64::try_from(value).ok()?).ok()
}
