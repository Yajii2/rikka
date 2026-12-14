use std::fmt;

use zeroize::Zeroizing;

use crate::askpass::ASKPASS_SOCKET;

const LONGEST_NAME: usize = 64;

const RESERVED: [&str; 22] = [
    "PATH",
    "HOME",
    "USER",
    "SHELL",
    "PWD",
    "TERM",
    "TMPDIR",
    "ENV",
    "IFS",
    "PS4",
    "CDPATH",
    "GLOBIGNORE",
    "SHELLOPTS",
    "PROMPT_COMMAND",
    "PAGER",
    "GIT_PAGER",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "SUDO_ASKPASS",
    ASKPASS_SOCKET,
];

const RESERVED_PREFIXES: [&str; 3] = ["LD_", "BASH", "RIKKA_"];

#[derive(Clone)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(Zeroizing::new(value.into()))
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(…)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SecretName(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameFault {
    #[error("is empty")]
    Empty,
    #[error("is longer than {LONGEST_NAME} characters")]
    Long,
    #[error(
        "is not an environment variable name (letters, digits and `_`, not starting with a digit)"
    )]
    Malformed,
    #[error("is a variable the environment already depends on")]
    Reserved,
}

impl SecretName {
    pub fn parse(name: &str) -> Result<SecretName, NameFault> {
        let mut letters = name.chars();
        let Some(first) = letters.next() else {
            return Err(NameFault::Empty);
        };
        if name.len() > LONGEST_NAME {
            return Err(NameFault::Long);
        }
        let shaped = (first == '_' || first.is_ascii_alphabetic())
            && letters.all(|letter| letter == '_' || letter.is_ascii_alphanumeric());
        if !shaped {
            return Err(NameFault::Malformed);
        }
        let reserved = RESERVED.contains(&name)
            || RESERVED_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix));
        match reserved {
            true => Err(NameFault::Reserved),
            false => Ok(SecretName(name.to_owned())),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SecretName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
