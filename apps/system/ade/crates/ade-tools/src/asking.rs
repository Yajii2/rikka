use std::path::PathBuf;

use crate::question::Question;
use crate::secret::{Secret, SecretName};
use crate::selection::Selection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    id: u64,
    request: Request,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Questions(Vec<Question>),
    Secrets(Vec<SecretAsk>),
    Password(PasswordAsk),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretAsk {
    name: SecretName,
    description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordAsk {
    command: String,
    folder: Option<PathBuf>,
    prompt: String,
    retry: bool,
}

#[derive(Debug)]
pub enum Response {
    Selections(Vec<Selection>),
    Secrets(Vec<(SecretName, Secret)>),
    Password { password: Secret, remember: bool },
    Declined,
}

impl Asking {
    #[must_use]
    pub fn new(id: u64, request: Request) -> Asking {
        Asking { id, request }
    }

    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub fn request(&self) -> &Request {
        &self.request
    }

    #[must_use]
    pub fn into_request(self) -> Request {
        self.request
    }
}

impl Request {
    pub(crate) fn outlives_runs(&self) -> bool {
        matches!(self, Request::Password(_))
    }
}

impl SecretAsk {
    #[must_use]
    pub fn new(name: SecretName, description: impl Into<String>) -> SecretAsk {
        SecretAsk {
            name,
            description: description.into(),
        }
    }

    #[must_use]
    pub fn name(&self) -> &SecretName {
        &self.name
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }
}

impl PasswordAsk {
    pub(crate) fn new(
        command: String,
        folder: Option<PathBuf>,
        prompt: String,
        retry: bool,
    ) -> PasswordAsk {
        PasswordAsk {
            command,
            folder,
            prompt,
            retry,
        }
    }

    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    #[must_use]
    pub fn folder(&self) -> Option<&PathBuf> {
        self.folder.as_ref()
    }

    #[must_use]
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    #[must_use]
    pub fn is_retry(&self) -> bool {
        self.retry
    }
}
