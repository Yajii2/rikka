use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Locator {
    File(PathBuf),
    Remote(Remote),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Remote {
    url: String,
    headers: Vec<(String, String)>,
}

impl Remote {
    #[must_use]
    pub fn new(url: impl Into<String>) -> Remote {
        Remote {
            url: url.into(),
            headers: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Remote {
        self.headers.push((name.into(), value.into()));
        self
    }

    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    #[must_use]
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }
}

impl Locator {
    #[must_use]
    pub fn remote(url: impl Into<String>) -> Locator {
        Locator::Remote(Remote::new(url))
    }
}

impl fmt::Display for Locator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Locator::File(path) => write!(formatter, "{}", path.display()),
            Locator::Remote(remote) => formatter.write_str(&remote.url),
        }
    }
}

impl From<Remote> for Locator {
    fn from(remote: Remote) -> Locator {
        Locator::Remote(remote)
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
