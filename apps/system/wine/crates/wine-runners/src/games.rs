use std::collections::HashSet;
use std::path::Path;

use rikka_fuzzy::{Needle, best};

const DATABASE: &str = "protonfixes/umu-database.csv";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub title: String,
    pub umu_id: String,
    pub executables: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameDatabase {
    games: Vec<Game>,
}

impl GameDatabase {
    #[must_use]
    pub fn open(runner: &Path) -> GameDatabase {
        match std::fs::read_to_string(runner.join(DATABASE)) {
            Ok(text) => GameDatabase::parse(&text),
            Err(_) => GameDatabase::default(),
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> GameDatabase {
        let mut games: Vec<Game> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for row in rows(text).into_iter().skip(1) {
            let [title, _store, _codename, umu_id, ..] = row.as_slice() else {
                continue;
            };
            if !umu_id.starts_with("umu-") || !seen.insert(umu_id.clone()) {
                continue;
            }
            let executables = row
                .get(6)
                .map(|strings| {
                    strings
                        .split(['|', ';'])
                        .map(|part| part.trim().to_ascii_lowercase())
                        .filter(|part| !part.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            games.push(Game {
                title: title.clone(),
                umu_id: umu_id.clone(),
                executables,
            });
        }
        GameDatabase { games }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    #[must_use]
    pub fn by_id(&self, umu_id: &str) -> Option<&Game> {
        self.games.iter().find(|game| game.umu_id == umu_id)
    }

    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<&Game> {
        let needle = Needle::with_smart_case(query.trim());
        if needle.is_empty() {
            return Vec::new();
        }
        best(
            self.games
                .iter()
                .filter_map(|game| Some((needle.score(&game.title)?, game))),
            limit,
        )
        .into_iter()
        .map(|(_, game)| game)
        .collect()
    }

    #[must_use]
    pub fn by_executable(&self, file_name: &str) -> Option<&Game> {
        let wanted = file_name.to_ascii_lowercase();
        self.games
            .iter()
            .find(|game| game.executables.contains(&wanted))
    }
}

fn rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (ch, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if field.is_empty() => quoted = true,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (ch, _) => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}
