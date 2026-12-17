use std::collections::BTreeMap;

use rikka_i18n::{Locale, negotiate};
use serde::Deserialize;

use crate::error::{Error, Result};

const DEFAULT: &str = "default";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Localized {
    default: String,
    translations: BTreeMap<Locale, String>,
}

impl Localized {
    #[must_use]
    pub fn new(default: impl Into<String>) -> Localized {
        Localized {
            default: default.into(),
            translations: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn default_text(&self) -> &str {
        &self.default
    }

    pub fn translations(&self) -> impl Iterator<Item = (&Locale, &str)> {
        self.translations
            .iter()
            .map(|(locale, text)| (locale, text.as_str()))
    }

    /// The text for a BCP 47 tag, negotiated like catalogs are; the default when none fits.
    #[must_use]
    pub fn for_language(&self, tag: &str) -> &str {
        let Ok(requested) = tag.parse::<Locale>() else {
            return &self.default;
        };
        let available: Vec<Locale> = self.translations.keys().cloned().collect();
        negotiate([&requested], &available)
            .and_then(|chosen| self.translations.get(&chosen))
            .map_or(&self.default, String::as_str)
    }

    pub(crate) fn check(&self, field: &str) -> Result<()> {
        if self.default.trim().is_empty() {
            return Err(Error::invalid(field, "is empty"));
        }
        for (locale, text) in &self.translations {
            if text.trim().is_empty() {
                return Err(Error::invalid(
                    field,
                    format!("its `{locale}` text is empty"),
                ));
            }
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for Localized {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Plain(String),
            Translated(BTreeMap<String, String>),
        }
        match Written::deserialize(deserializer)? {
            Written::Plain(default) => Ok(Localized::new(default)),
            Written::Translated(mut translations) => {
                let default = translations.remove(DEFAULT).ok_or_else(|| {
                    serde::de::Error::custom("a translated text needs its `default` text")
                })?;
                let translations = translations
                    .into_iter()
                    .map(|(tag, text)| match tag.parse::<Locale>() {
                        Ok(locale) => Ok((locale, text)),
                        Err(_) => Err(serde::de::Error::custom(format!(
                            "`{tag}` is not a language tag such as `ja` or `pt-BR`"
                        ))),
                    })
                    .collect::<Result<_, D::Error>>()?;
                Ok(Localized {
                    default,
                    translations,
                })
            }
        }
    }
}
