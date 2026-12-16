use std::path::{Path, PathBuf};

use rikka_file_format::JsonFormat;
use serde::{Deserialize, Serialize};
use social_kit::Address;

use crate::tree::Tree;

const FORMAT: JsonFormat = JsonFormat::new("rikka-social-layouts");
const FILE: &str = "layouts.json";
const UNREADABLE_FILE: &str = "layouts.unreadable.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opened {
    Start,
    Service {
        service: String,
        address: Option<Address>,
    },
    Inbox,
    Alerts,
    Saved,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub tree: Tree<Opened>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    last: Option<Tree<Opened>>,
    named: Vec<Named>,
    seen: i64,
    quiet: bool,
}

#[derive(Debug)]
pub struct Layouts {
    file: PathBuf,
    stored: Stored,
}

impl Layouts {
    #[must_use]
    pub fn open(folder: &Path) -> Layouts {
        let file = folder.join(FILE);
        let stored = match FORMAT.load(&file) {
            Ok(stored) => stored,
            Err(rikka_file_format::Error::Read { source, .. })
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                Stored::default()
            }
            Err(error) => {
                let aside = folder.join(UNREADABLE_FILE);
                tracing::warn!(
                    "failed to read social layouts, keeping them as {}: {error}",
                    aside.display()
                );
                if let Err(error) = std::fs::rename(&file, &aside) {
                    tracing::warn!("failed to keep the unreadable social layouts: {error}");
                }
                Stored::default()
            }
        };
        Layouts { file, stored }
    }

    pub fn save(&self) -> Result<(), rikka_file_format::Error> {
        FORMAT.save(&self.file, &self.stored)
    }

    #[must_use]
    pub fn last(&self) -> Option<&Tree<Opened>> {
        self.stored.last.as_ref()
    }

    pub fn remember(&mut self, tree: Tree<Opened>) {
        self.stored.last = Some(tree);
    }

    #[must_use]
    pub fn named(&self) -> &[Named] {
        &self.stored.named
    }

    pub fn name(&mut self, name: &str, tree: Tree<Opened>) {
        let name = name.trim().to_owned();
        match self
            .stored
            .named
            .iter_mut()
            .find(|named| named.name == name)
        {
            Some(named) => named.tree = tree,
            None => self.stored.named.push(Named { name, tree }),
        }
    }

    pub fn forget(&mut self, name: &str) -> bool {
        let before = self.stored.named.len();
        self.stored.named.retain(|named| named.name != name);
        self.stored.named.len() != before
    }

    #[must_use]
    pub fn seen(&self) -> i64 {
        self.stored.seen
    }

    pub fn see(&mut self, until: i64) {
        self.stored.seen = self.stored.seen.max(until);
    }

    #[must_use]
    pub fn is_quiet(&self) -> bool {
        self.stored.quiet
    }

    pub fn set_quiet(&mut self, quiet: bool) {
        self.stored.quiet = quiet;
    }
}
