use std::fmt;

use crate::args::Value;
use crate::locale::Locale;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumberStyle {
    Decimal,
    Integer,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateLength {
    Short,
    Medium,
    Long,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    Number(NumberStyle),
    Date(DateLength),
    Time(DateLength),
}

impl Style {
    pub(crate) const PLURAL_COUNT: Self = Self::Number(NumberStyle::Decimal);

    pub(crate) const KINDS: [&'static str; 3] = ["number", "date", "time"];

    pub(crate) fn parse(kind: &str, style: Option<&str>) -> Result<Self, String> {
        let length = |style: Option<&str>| match style {
            None | Some("medium") => Ok(DateLength::Medium),
            Some("short") => Ok(DateLength::Short),
            Some("long") => Ok(DateLength::Long),
            Some("full") => Ok(DateLength::Full),
            Some(other) => Err(format!(
                "unknown {kind} style `{other}`: expected `short`, `medium`, `long` or `full`"
            )),
        };
        Ok(match kind {
            "number" => Self::Number(match style {
                None => NumberStyle::Decimal,
                Some("integer") => NumberStyle::Integer,
                Some("percent") => NumberStyle::Percent,
                Some(other) => {
                    return Err(format!(
                        "unknown number style `{other}`: expected `integer` or `percent`"
                    ));
                }
            }),
            "date" => Self::Date(length(style)?),
            "time" => Self::Time(length(style)?),
            other => return Err(format!("`{other}` is not a formatted placeholder type")),
        })
    }
}

/// Writes argument values in a locale's conventions. Dates and times are Unix milliseconds.
pub trait Formatter: Send + Sync + fmt::Debug {
    fn format(
        &self,
        locale: &Locale,
        value: Value<'_>,
        style: Style,
        out: &mut dyn fmt::Write,
    ) -> fmt::Result;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Plain;

impl Formatter for Plain {
    fn format(
        &self,
        _locale: &Locale,
        value: Value<'_>,
        _style: Style,
        out: &mut dyn fmt::Write,
    ) -> fmt::Result {
        write!(out, "{value}")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Formatting<'a> {
    pub locale: &'a Locale,
    pub formatter: &'a dyn Formatter,
}

impl<'a> Formatting<'a> {
    pub fn plain(locale: &'a Locale) -> Self {
        Self {
            locale,
            formatter: &Plain,
        }
    }

    pub(crate) fn write(
        self,
        value: Value<'_>,
        style: Style,
        out: &mut dyn fmt::Write,
    ) -> fmt::Result {
        self.formatter.format(self.locale, value, style, out)
    }
}
