use std::time::{Duration, SystemTime};

use rikka_app_manifest::LANGUAGE_KEY;
use rikka_i18n::Locale;
use rikka_settings::Value;

use crate::abi::violation;
use crate::application::current_services;
use crate::ffi;
pub(crate) use crate::localization::{MessageArgs, TextList};
use crate::localization::{byte_units, date_length, duration_style, formats, fraction, moment};
use crate::window;

pub(crate) fn tr(key: &str) -> String {
    rikka_i18n::tr(key).to_string()
}

pub(crate) fn tr_with(key: &str, args: &mut MessageArgs) -> String {
    rikka_i18n::global().tr_with(key, &args.args()).to_string()
}

pub(crate) fn language() -> String {
    rikka_i18n::current_locale().to_string()
}

pub(crate) fn set_language(tag: &str) {
    if !tag.is_empty() && tag.parse::<Locale>().is_err() {
        violation(format!("`{tag}` is not a BCP 47 language tag"));
    }
    rikka_i18n::choose_language(Some(tag).filter(|tag| !tag.is_empty()));
    if let Some(services) = current_services() {
        let stored = services
            .settings()
            .write(LANGUAGE_KEY, Value::String(tag.to_owned()));
        if stored != ffi::Status::Ok {
            tracing::warn!("the language choice lasts only until the application ends");
        }
    }
    window::invalidate_all();
}

pub(crate) fn format_number(
    value: f64,
    minimum_fraction_digits: u32,
    maximum_fraction_digits: u32,
) -> String {
    let fraction = fraction(minimum_fraction_digits, maximum_fraction_digits);
    formats().number(value, fraction)
}

pub(crate) fn format_integer(value: i64) -> String {
    formats().integer(value)
}

pub(crate) fn format_percent(ratio: f64, maximum_fraction_digits: u32) -> String {
    formats().percent(ratio, fraction(0, maximum_fraction_digits))
}

pub(crate) fn format_currency(amount: f64, currency: &str) -> String {
    formats()
        .currency(amount, currency)
        .unwrap_or_else(|error| violation(error))
}

pub(crate) fn format_date(time: i64, length: ffi::DateLength) -> String {
    formats().date(moment(time), date_length(length))
}

pub(crate) fn format_time(time: i64, length: ffi::DateLength) -> String {
    formats().time(moment(time), date_length(length))
}

pub(crate) fn format_date_time(time: i64, date: ffi::DateLength, clock: ffi::DateLength) -> String {
    formats().date_time(moment(time), date_length(date), date_length(clock))
}

pub(crate) fn format_relative_time(time: i64) -> String {
    formats().relative_to(moment(time), SystemTime::now())
}

pub(crate) fn format_bytes(bytes: u64, units: ffi::ByteUnits) -> String {
    formats().bytes(bytes, byte_units(units))
}

pub(crate) fn format_duration(milliseconds: u64, style: ffi::DurationStyle) -> String {
    formats().duration(Duration::from_millis(milliseconds), duration_style(style))
}

pub(crate) fn message_args_new() -> MessageArgs {
    MessageArgs::default()
}

pub(crate) fn message_args_set_text(args: &mut MessageArgs, name: &str, value: &str) {
    args.set_text(name, value);
}

pub(crate) fn message_args_set_int(args: &mut MessageArgs, name: &str, value: i64) {
    args.set_int(name, value);
}

pub(crate) fn message_args_set_double(args: &mut MessageArgs, name: &str, value: f64) {
    args.set_double(name, value);
}

pub(crate) fn text_list_new() -> TextList {
    TextList::default()
}

pub(crate) fn text_list_append(list: &mut TextList, item: &str) {
    list.append(item);
}

pub(crate) fn text_list_format(list: &mut TextList, style: ffi::ListStyle) -> String {
    list.format(style)
}
