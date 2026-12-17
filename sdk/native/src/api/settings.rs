use rikka_settings::{Value, ValueType};

use crate::abi::{AnyThread, Closure, violation};
use crate::ffi;
pub(crate) use crate::settings::Settings;

pub(crate) fn settings_get_bool(settings: &Settings, key: &str) -> bool {
    match settings.read(key, ValueType::Bool) {
        Value::Bool(value) => value,
        other => unreachable!("a flag setting resolved to {other:?}"),
    }
}

pub(crate) fn settings_get_int(settings: &Settings, key: &str) -> i64 {
    match settings.read(key, ValueType::Int) {
        Value::Int(value) => value,
        other => unreachable!("a whole-number setting resolved to {other:?}"),
    }
}

pub(crate) fn settings_get_double(settings: &Settings, key: &str) -> f64 {
    match settings.read(key, ValueType::Float) {
        Value::Float(value) => value,
        other => unreachable!("a fractional setting resolved to {other:?}"),
    }
}

pub(crate) fn settings_get_string(settings: &Settings, key: &str) -> String {
    settings.string(key)
}

pub(crate) fn settings_get_json(settings: &Settings, key: &str) -> String {
    let value = match settings.key_type(key) {
        kind @ (ValueType::List | ValueType::Table) => settings.read(key, kind),
        other => violation(format!("`{key}` holds {other:?}, not a list or table")),
    };
    serde_json::to_string(&value).expect("settings values encode as JSON")
}

pub(crate) fn settings_set_bool(settings: &Settings, key: &str, value: bool) -> ffi::Status {
    settings.write(key, Value::Bool(value))
}

pub(crate) fn settings_set_int(settings: &Settings, key: &str, value: i64) -> ffi::Status {
    settings.write(key, Value::Int(value))
}

pub(crate) fn settings_set_double(settings: &Settings, key: &str, value: f64) -> ffi::Status {
    if !value.is_finite() {
        violation(format!("`{key}` cannot hold {value}"));
    }
    settings.write(key, Value::Float(value))
}

pub(crate) fn settings_set_string(settings: &Settings, key: &str, value: &str) -> ffi::Status {
    settings.write(key, Value::String(value.to_owned()))
}

pub(crate) fn settings_set_json(settings: &Settings, key: &str, json: &str) -> ffi::Status {
    settings.write_json(key, json)
}

pub(crate) fn settings_reset(settings: &Settings, key: &str) -> ffi::Status {
    settings.reset(key)
}

pub(crate) fn settings_is_locked(settings: &Settings, key: &str) -> bool {
    settings.is_locked(key)
}

pub(crate) fn settings_on_change(_: &Settings, callback: Closure<ffi::SettingFn, AnyThread>) {
    Settings::on_change(callback);
}
