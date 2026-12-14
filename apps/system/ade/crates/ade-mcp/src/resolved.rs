use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ade_tools::{Masks, Secret};

use crate::server::Server;
use crate::vault::{Unlocked, Vault};

const LOCKED: &str = "the keyring is locked";

const VAULTLESS: &str = "there is no keyring to keep secrets in";

#[derive(Clone, Debug, Default)]
pub(crate) struct Resolved {
    values: BTreeMap<String, Secret>,
    unreadable: Option<String>,
}

pub(crate) struct Resolver<'a> {
    vault: Option<&'a Vault>,
    keyring: Option<Result<Unlocked, String>>,
    read: BTreeMap<(PathBuf, String), Option<Secret>>,
}

impl Resolved {
    pub(crate) fn value(&self, name: &str) -> Option<String> {
        self.values
            .get(name)
            .map(|secret| secret.expose().to_owned())
    }

    pub(crate) fn unreadable(&self) -> Option<&str> {
        self.unreadable.as_deref()
    }

    pub(crate) fn masks(&self) -> Masks {
        Masks::new(
            self.values
                .iter()
                .map(|(name, secret)| (name.as_str(), secret)),
        )
    }
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(vault: Option<&'a Vault>) -> Resolver<'a> {
        Resolver {
            vault,
            keyring: None,
            read: BTreeMap::new(),
        }
    }

    pub(crate) async fn resolve(
        &mut self,
        server: &Server,
        place: &Path,
        given: &[(String, Secret)],
    ) -> Resolved {
        let mut resolved = Resolved::default();
        for name in server.secret_names() {
            if let Some((_, secret)) = given.iter().find(|(given, _)| *given == name) {
                resolved.values.insert(name, secret.clone());
                continue;
            }
            match self.read(place, &name).await {
                Ok(Some(secret)) => {
                    resolved.values.insert(name, secret);
                }
                Ok(None) => {}
                Err(trouble) => resolved.unreadable = Some(trouble),
            }
        }
        resolved
    }

    async fn read(&mut self, place: &Path, name: &str) -> Result<Option<Secret>, String> {
        let key = (place.to_path_buf(), name.to_owned());
        if let Some(found) = self.read.get(&key) {
            return Ok(found.clone());
        }
        let opened = match self.keyring.take() {
            Some(opened) => opened,
            None => self.open().await,
        };
        let keyring = self
            .keyring
            .insert(opened)
            .as_ref()
            .map_err(String::clone)?;
        let found = keyring
            .secret(place, name)
            .await
            .map_err(|error| format!("failed to read the secret {name}: {error}"))?;
        self.read.insert(key, found.clone());
        Ok(found)
    }

    async fn open(&self) -> Result<Unlocked, String> {
        let vault = self.vault.ok_or_else(|| VAULTLESS.to_owned())?;
        vault.unlocked().await.map_err(|error| match error {
            rikka_secrets::Error::Locked | rikka_secrets::Error::Dismissed => LOCKED.to_owned(),
            error => format!("failed to open the keyring: {error}"),
        })
    }
}
