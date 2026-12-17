use rikka_i18n_format::{ByteUnits, Error, Formats, Fraction};

use crate::formats;

#[test]
fn numbers_follow_the_locale() {
    let cases = [
        ("en", 1234.5678, Fraction::STANDARD, "1,234.568"),
        ("de", 1234.5678, Fraction::STANDARD, "1.234,568"),
        ("en", 2.5, Fraction::WHOLE, "3"),
        (
            "en",
            2.0,
            Fraction::new(2, 2).expect("valid digits"),
            "2.00",
        ),
        (
            "en",
            -0.125,
            Fraction::up_to(2).expect("valid digits"),
            "-0.13",
        ),
        ("en", f64::INFINITY, Fraction::STANDARD, "∞"),
        ("en", f64::NAN, Fraction::STANDARD, "NaN"),
    ];
    for (tag, value, fraction, expected) in cases {
        assert_eq!(
            formats(tag).number(value, fraction),
            expected,
            "{tag} {value}"
        );
    }
    assert_eq!(formats("ja").integer(-1_234_567), "-1,234,567");
    assert!(Fraction::new(3, 2).is_none());
    assert!(Fraction::up_to(21).is_none());
}

#[test]
fn percentages_take_ratios() {
    assert_eq!(formats("en").percent(0.256, Fraction::WHOLE), "26%");
    assert_eq!(
        formats("en").percent(0.07, Fraction::up_to(1).expect("valid digits")),
        "7%"
    );
}

#[test]
fn currencies_use_their_symbol_and_minor_units() {
    let en = formats("en-US");
    assert_eq!(en.currency(1234.5, "USD").as_deref(), Ok("$1,234.50"));
    assert_eq!(en.currency(1234.5, "usd").as_deref(), Ok("$1,234.50"));
    assert_eq!(
        en.currency(1.0, "US"),
        Err(Error::InvalidCurrency("US".to_owned()))
    );
}

#[test]
fn byte_sizes_pick_their_unit() {
    let en = formats("en");
    let cases = [
        (512, ByteUnits::Decimal, "512\u{a0}B"),
        (1_500_000, ByteUnits::Decimal, "1.5\u{a0}MB"),
        (1536, ByteUnits::Binary, "1.5\u{a0}KiB"),
        (1024 * 1024, ByteUnits::Binary, "1\u{a0}MiB"),
    ];
    for (bytes, units, expected) in cases {
        assert_eq!(en.bytes(bytes, units), expected);
    }
    assert_eq!(
        formats("de").bytes(1_500_000, ByteUnits::Decimal),
        "1,5\u{a0}MB"
    );
}

#[test]
fn invalid_locales_are_refused() {
    assert!(matches!(
        Formats::new("not a locale"),
        Err(Error::InvalidLocale(_))
    ));
}
