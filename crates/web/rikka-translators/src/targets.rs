use rikka_languages::Language;

use crate::engine::Engine;

const ENGLISH: &str = "en";
const MAJOR: [&str; 20] = [
    "en", "ja", "zh-Hans", "zh-Hant", "ko", "es", "fr", "de", "it", "pt", "ru", "ar", "hi", "id",
    "th", "vi", "tr", "nl", "pl", "uk",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Targets {
    pub languages: Vec<Language>,
    pub major: usize,
}

impl Targets {
    pub fn endonyms(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.languages.iter().map(|language| language.native_name())
    }

    #[must_use]
    pub fn position(&self, language: &Language) -> Option<usize> {
        self.languages.iter().position(|listed| listed == language)
    }
}

impl Engine {
    #[must_use]
    pub fn targets(self) -> Targets {
        let interface = interface_language();
        let mut languages: Vec<Language> = MAJOR
            .iter()
            .filter_map(|tag| Language::from_tag(tag))
            .filter(|language| self.serves(language))
            .collect();
        if !languages.contains(&interface) && self.serves(&interface) {
            languages.insert(0, interface);
        }
        let major = languages.len();
        let rest: Vec<Language> = Language::all()
            .filter(|language| self.serves(language) && !languages.contains(language))
            .collect();
        languages.extend(rest);
        Targets { languages, major }
    }
}

#[must_use]
pub fn interface_language() -> Language {
    Language::lookup(&rikka_i18n::current_locale().to_string())
        .or_else(|| Language::from_tag(ENGLISH))
        .expect("language table lists English")
}
