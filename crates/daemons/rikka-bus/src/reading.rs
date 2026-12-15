use zbus::Variant;

pub(crate) const NULL_OBJECT_PATH: &str = "/";

pub(crate) fn text<'a>(value: &'a Variant<'a>) -> Option<&'a str> {
    match unwrapped(value) {
        Variant::Str(text) => Some(text.as_str()),
        Variant::ObjectPath(path) => Some(path.as_str()),
        _ => None,
    }
}

pub(crate) fn object_path<'a>(value: &'a Variant<'a>) -> Option<&'a str> {
    match unwrapped(value) {
        Variant::ObjectPath(path) if path.as_str() != NULL_OBJECT_PATH => Some(path.as_str()),
        _ => None,
    }
}

pub(crate) fn int64(value: &Variant<'_>) -> Option<i64> {
    match unwrapped(value) {
        Variant::I64(number) => Some(*number),
        Variant::U64(number) => i64::try_from(*number).ok(),
        Variant::I32(number) => Some(i64::from(*number)),
        Variant::U32(number) => Some(i64::from(*number)),
        Variant::I16(number) => Some(i64::from(*number)),
        Variant::U16(number) => Some(i64::from(*number)),
        Variant::U8(number) => Some(i64::from(*number)),
        Variant::F64(number) if number.is_finite() => Some(*number as i64),
        _ => None,
    }
}

pub(crate) fn uint64(value: &Variant<'_>) -> Option<u64> {
    match unwrapped(value) {
        Variant::U64(number) => Some(*number),
        _ => u64::try_from(int64(value)?).ok(),
    }
}

pub(crate) fn double(value: &Variant<'_>) -> Option<f64> {
    match unwrapped(value) {
        Variant::F64(number) if number.is_finite() => Some(*number),
        _ => int64(value).map(|number| number as f64),
    }
}

pub(crate) fn boolean(value: &Variant<'_>) -> Option<bool> {
    match unwrapped(value) {
        Variant::Bool(flag) => Some(*flag),
        _ => None,
    }
}

pub(crate) fn texts(value: &Variant<'_>) -> Vec<String> {
    match unwrapped(value) {
        Variant::Array(array) => array
            .iter()
            .filter_map(text)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .collect(),
        Variant::Str(text) if !text.is_empty() => vec![text.as_str().to_owned()],
        _ => Vec::new(),
    }
}

fn unwrapped<'a>(value: &'a Variant<'a>) -> &'a Variant<'a> {
    match value {
        Variant::Variant(inner) => unwrapped(inner),
        other => other,
    }
}
