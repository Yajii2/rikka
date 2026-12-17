use rikka_i18n::{I18n, args};
use rikka_i18n_format::MessageFormatter;

use crate::pi_day_noon;

#[test]
fn catalog_placeholders_are_localized() {
    let i18n = I18n::builder()
        .source(
            "de.toml",
            "summary = \"{count, number} Dateien, {ratio, number, percent}, {when, date, long}\"\n\
             items = \"{n, plural, one {# Element} other {# Elemente}}\"",
        )
        .locale("de")
        .formatter(MessageFormatter)
        .build()
        .expect("a valid catalog");
    let when = pi_day_noon()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .expect("after the epoch")
        .as_millis();
    let when = i64::try_from(when).expect("a millisecond count in range");
    assert_eq!(
        &*i18n.tr_with("summary", &args![count = 1234, ratio = 0.5, when = when]),
        "1.234 Dateien, 50\u{a0}%, 14. März 2024"
    );
    assert_eq!(&*i18n.tr_with("items", &args![n = 1000]), "1.000 Elemente");
}
