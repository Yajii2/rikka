use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use rikka_sync::Mutex;
use tokio::process::Command;

use crate::masks::Masks;
use crate::secret::{Secret, SecretName};

#[derive(Clone, Default)]
pub(crate) struct Secrets {
    kept: Arc<Mutex<Kept>>,
}

#[derive(Default)]
struct Kept {
    values: BTreeMap<SecretName, Secret>,
    masks: Masks,
}

impl Secrets {
    pub(crate) fn new() -> Secrets {
        Secrets::default()
    }

    pub(crate) fn keep(&self, name: SecretName, secret: Secret) {
        let mut kept = self.kept.lock();
        kept.values.insert(name, secret);
        kept.masks = Masks::new(
            kept.values
                .iter()
                .map(|(name, secret)| (name.as_str(), secret)),
        );
    }

    pub(crate) fn masks(&self) -> Masks {
        self.kept.lock().masks.clone()
    }

    pub(crate) fn apply(&self, command: &mut Command) {
        for (name, secret) in &self.kept.lock().values {
            command.env(name.as_str(), secret.expose());
        }
    }
}

impl fmt::Debug for Secrets {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Secrets")
            .field("names", &self.kept.lock().values.keys())
            .finish()
    }
}
