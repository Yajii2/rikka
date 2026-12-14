use std::collections::BTreeSet;

const SECRET: &str = "secret:";

const NAME_PUNCTUATION: [char; 3] = ['_', '.', '-'];

pub(crate) type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

pub(crate) struct Expander<'a> {
    variables: Lookup<'a>,
    secrets: Lookup<'a>,
    unset: BTreeSet<String>,
    wanted: BTreeSet<String>,
}

impl<'a> Expander<'a> {
    pub(crate) fn new(variables: Lookup<'a>, secrets: Lookup<'a>) -> Expander<'a> {
        Expander {
            variables,
            secrets,
            unset: BTreeSet::new(),
            wanted: BTreeSet::new(),
        }
    }

    pub(crate) fn unset(&self) -> Vec<String> {
        self.unset.iter().cloned().collect()
    }

    pub(crate) fn wanted(&self) -> Vec<String> {
        self.wanted.iter().cloned().collect()
    }

    pub(crate) fn into_wanted(self) -> BTreeSet<String> {
        self.wanted
    }

    pub(crate) fn expand(&mut self, text: &str) -> String {
        let mut expanded = String::with_capacity(text.len());
        let mut rest = text;

        while let Some(at) = rest.find("${") {
            expanded.push_str(&rest[..at]);
            let after = &rest[at + 2..];
            match after
                .find('}')
                .and_then(|end| self.reference(&after[..end]).map(|value| (end, value)))
            {
                Some((end, value)) => {
                    expanded.push_str(&value);
                    rest = &after[end + 1..];
                }
                None => {
                    expanded.push_str("${");
                    rest = after;
                }
            }
        }

        expanded.push_str(rest);
        expanded
    }

    fn reference(&mut self, inner: &str) -> Option<String> {
        if let Some(name) = inner.strip_prefix(SECRET) {
            if !is_secret_name(name) {
                return None;
            }
            return Some((self.secrets)(name).unwrap_or_else(|| {
                self.wanted.insert(name.to_owned());
                String::new()
            }));
        }

        let (name, fallback) = match inner.split_once(":-") {
            Some((name, fallback)) => (name, Some(fallback)),
            None => (inner, None),
        };
        if !is_name(name) {
            return None;
        }

        let found = (self.variables)(name).filter(|value| !value.is_empty());
        match (found, fallback) {
            (Some(value), _) => Some(value),
            (None, Some(fallback)) => Some(fallback.to_owned()),
            (None, None) => {
                self.unset.insert(name.to_owned());
                Some(String::new())
            }
        }
    }
}

#[must_use]
pub fn secret_reference(name: &str) -> String {
    format!("${{{SECRET}{name}}}")
}

#[must_use]
pub fn referenced_secret(value: &str) -> Option<&str> {
    value
        .strip_prefix("${")
        .and_then(|inner| inner.strip_suffix('}'))
        .and_then(|inner| inner.strip_prefix(SECRET))
        .filter(|name| is_secret_name(name))
}

#[must_use]
pub fn secret_name(server: &str, key: &str) -> String {
    let named = |part: &str| -> String {
        part.trim()
            .chars()
            .map(|letter| {
                match letter.is_ascii_alphanumeric() || NAME_PUNCTUATION.contains(&letter) {
                    true => letter,
                    false => '-',
                }
            })
            .collect()
    };
    format!("{}.{}", named(server), named(key))
}

pub(crate) fn is_secret_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || NAME_PUNCTUATION.contains(&letter))
}

fn is_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && letters.all(|letter| letter == '_' || letter.is_ascii_alphanumeric())
}
