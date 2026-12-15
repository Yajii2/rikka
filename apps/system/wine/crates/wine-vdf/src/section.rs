#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Section(Section),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub(crate) entries: Vec<(String, Value)>,
}

impl Section {
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            Value::Section(_) => None,
        }
    }

    #[must_use]
    pub fn section(&self, key: &str) -> Option<&Section> {
        match self.get(key)? {
            Value::Section(section) => Some(section),
            Value::Text(_) => None,
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }

    pub fn sections(&self) -> impl Iterator<Item = (&str, &Section)> {
        self.entries().filter_map(|(name, value)| match value {
            Value::Section(section) => Some((name, section)),
            Value::Text(_) => None,
        })
    }
}
