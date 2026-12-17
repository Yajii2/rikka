use std::time::Duration;

use rikka_i18n_format::{DateLength, DurationStyle, RelativeUnit};

use crate::{formats, pi_day_noon};

#[test]
fn dates_follow_the_length() {
    let en = formats("en");
    let cases = [
        (DateLength::Short, "3/14/24"),
        (DateLength::Medium, "Mar 14, 2024"),
        (DateLength::Long, "March 14, 2024"),
        (DateLength::Full, "Thursday, March 14, 2024"),
    ];
    for (length, expected) in cases {
        assert_eq!(en.date(pi_day_noon(), length), expected);
    }
    assert_eq!(
        formats("ja").date(pi_day_noon(), DateLength::Long),
        "2024年3月14日"
    );
}

#[test]
fn times_show_minutes_or_seconds() {
    let en = formats("en");
    let short = en.time(pi_day_noon(), DateLength::Short);
    let medium = en.time(pi_day_noon(), DateLength::Medium);
    assert_eq!(short.matches(':').count(), 1, "{short}");
    assert_eq!(medium.matches(':').count(), 2, "{medium}");
    let both = en.date_time(pi_day_noon(), DateLength::Long, DateLength::Short);
    assert!(both.starts_with("March 14, 2024"), "{both}");
}

#[test]
fn relative_times_name_days_and_pick_units() {
    let en = formats("en");
    assert_eq!(en.relative(-1, RelativeUnit::Day), "yesterday");
    assert_eq!(en.relative(3, RelativeUnit::Hour), "in 3 hours");
    assert_eq!(formats("ja").relative(-1, RelativeUnit::Day), "昨日");

    let now = pi_day_noon();
    let cases = [
        (now, "now"),
        (now - Duration::from_secs(90 * 60), "2 hours ago"),
        (now + Duration::from_secs(59), "in 59 seconds"),
        (now - Duration::from_secs(10 * 86_400), "last week"),
        (now + Duration::from_secs(400 * 86_400), "next year"),
    ];
    for (at, expected) in cases {
        assert_eq!(en.relative_to(at, now), expected);
    }
}

#[test]
fn durations_follow_the_style() {
    let en = formats("en");
    let span = Duration::from_secs(3_723);
    let cases = [
        (DurationStyle::Long, "1 hour, 2 minutes, 3 seconds"),
        (DurationStyle::Short, "1 hr, 2 min, 3 sec"),
        (DurationStyle::Digital, "1:02:03"),
    ];
    for (style, expected) in cases {
        assert_eq!(en.duration(span, style), expected);
    }
}
