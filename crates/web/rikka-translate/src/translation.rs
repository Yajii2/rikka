use rikka_languages::Language;

use crate::unit::Output;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub outputs: Vec<Output>,
}

impl Translation {
    #[must_use]
    pub fn detected(&self) -> Option<Language> {
        majority(self.outputs.iter().filter_map(|output| output.source))
    }
}

#[must_use]
pub fn majority(languages: impl IntoIterator<Item = Language>) -> Option<Language> {
    let mut votes: Vec<(Language, usize)> = Vec::new();
    for language in languages {
        match votes.iter_mut().find(|(known, _)| *known == language) {
            Some((_, count)) => *count += 1,
            None => votes.push((language, 1)),
        }
    }
    votes
        .iter()
        .enumerate()
        .max_by_key(|(order, (_, count))| (*count, std::cmp::Reverse(*order)))
        .map(|(_, (language, _))| *language)
}
