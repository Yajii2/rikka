use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Locator {
    File(PathBuf),
    Remote(String),
}

impl Locator {
    #[must_use]
    pub fn remote(url: impl Into<String>) -> Locator {
        Locator::Remote(url.into())
    }
}

impl fmt::Display for Locator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Locator::File(path) => write!(formatter, "{}", path.display()),
            Locator::Remote(url) => formatter.write_str(url),
        }
    }
}

impl From<PathBuf> for Locator {
    fn from(path: PathBuf) -> Locator {
        Locator::File(path)
    }
}

impl From<&Path> for Locator {
    fn from(path: &Path) -> Locator {
        Locator::File(path.to_owned())
    }
}

impl From<&PathBuf> for Locator {
    fn from(path: &PathBuf) -> Locator {
        Locator::File(path.clone())
    }
}

impl From<&Locator> for Locator {
    fn from(locator: &Locator) -> Locator {
        locator.clone()
    }
}
