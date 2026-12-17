use std::fmt;

use rikka_i18n::{Formatter, Locale, NumberStyle, Style, Value};

use crate::formats::Formats;
use crate::moment;
use crate::numbers::Fraction;

/// Formats catalog message arguments with ICU4X; install it with `I18nBuilder::formatter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MessageFormatter;

impl Formatter for MessageFormatter {
    fn format(
        &self,
        locale: &Locale,
        value: Value<'_>,
        style: Style,
        out: &mut dyn fmt::Write,
    ) -> fmt::Result {
        let formats = match Formats::shared(&locale.to_string()) {
            Ok(formats) => formats,
            Err(error) => {
                tracing::warn!(%error, "formatting a message argument unlocalized");
                return write!(out, "{value}");
            }
        };
        let number = match value {
            Value::Text(text) => return out.write_str(text),
            Value::Int(number) => Number::Int(number),
            Value::Float(number) => Number::Float(number),
        };
        let text = match style {
            Style::Number(NumberStyle::Decimal) => match number {
                Number::Int(number) => formats.integer(number),
                Number::Float(number) => formats.number(number, Fraction::STANDARD),
            },
            Style::Number(NumberStyle::Integer) => match number {
                Number::Int(number) => formats.integer(number),
                Number::Float(number) => formats.number(number, Fraction::WHOLE),
            },
            Style::Number(NumberStyle::Percent) => {
                formats.percent(number.as_f64(), Fraction::WHOLE)
            }
            Style::Date(length) | Style::Time(length) => {
                let Some(at) = number.as_millis().and_then(moment::from_unix_millis) else {
                    return write!(out, "{value}");
                };
                match style {
                    Style::Date(_) => formats.date(at, length),
                    _ => formats.time(at, length),
                }
            }
        };
        out.write_str(&text)
    }
}

#[derive(Clone, Copy)]
enum Number {
    Int(i64),
    Float(f64),
}

impl Number {
    #[expect(
        clippy::cast_precision_loss,
        reason = "percentages of integers beyond 2^53 are not meaningful"
    )]
    fn as_f64(self) -> f64 {
        match self {
            Self::Int(number) => number as f64,
            Self::Float(number) => number,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value was checked to be a finite millisecond count in range"
    )]
    fn as_millis(self) -> Option<i64> {
        match self {
            Self::Int(number) => Some(number),
            Self::Float(number) if number.is_finite() && number.abs() < 9.0e18 => {
                Some(number.round() as i64)
            }
            Self::Float(_) => None,
        }
    }
}
