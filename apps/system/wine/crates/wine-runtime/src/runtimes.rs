use std::path::PathBuf;

use rikka_net::{CancelToken, Client};
use wine_install::{Installer, Package, Progress};

use crate::error::{Error, Result};
use crate::runtime::{InstalledRuntime, RuntimeId};
use crate::sums::digest_for;

pub const VALVE: &str = "https://repo.steampowered.com";

const CHANNEL: &str = "latest-container-runtime-depot";
const VERSIONS: &str = "VERSIONS.txt";

#[derive(Clone, Debug)]
pub struct Runtimes {
    root: PathBuf,
    origin: String,
    client: Client,
    installer: Installer,
}

impl Runtimes {
    #[must_use]
    pub fn new(
        root: impl Into<PathBuf>,
        origin: impl Into<String>,
        client: Client,
        installer: Installer,
    ) -> Runtimes {
        Runtimes {
            root: root.into(),
            origin: origin.into(),
            client,
            installer,
        }
    }

    #[must_use]
    pub fn installed(&self, id: RuntimeId) -> Option<InstalledRuntime> {
        let path = self.root.join(id.variant());
        if !InstalledRuntime::holds_entry_point(&path) {
            return None;
        }
        let version = std::fs::read_to_string(path.join(VERSIONS))
            .ok()
            .and_then(|text| version_in(&text, id.codename()));
        Some(InstalledRuntime { id, path, version })
    }

    pub async fn latest(&self, id: RuntimeId) -> Result<String> {
        let url = format!(
            "{}/{}/images/{CHANNEL}/VERSION.txt",
            self.origin,
            id.variant()
        );
        let text = self.client.get_text(url).await.map_err(Error::Lookup)?;
        let version = text.trim().to_owned();
        if version.is_empty()
            || !version
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
        {
            return Err(Error::Unlisted("version".to_owned()));
        }
        Ok(version)
    }

    pub async fn install(
        &self,
        id: RuntimeId,
        version: &str,
        cancel: CancelToken,
        progress: impl Fn(Progress) + Send + Sync + 'static,
    ) -> Result<InstalledRuntime> {
        let folder = format!("{}/{}/images/{version}", self.origin, id.variant());
        let sums = self
            .client
            .get_text(format!("{folder}/SHA256SUMS"))
            .await
            .map_err(Error::Lookup)?;
        let sha256 = digest_for(&sums, id.archive())
            .ok_or_else(|| Error::Unlisted(id.archive().to_owned()))?;
        let package = Package {
            url: format!("{folder}/{}", id.archive()),
            file_name: format!("{version}-{}", id.archive()),
            sha256,
        };
        let path = self.root.join(id.variant());
        self.installer
            .install(
                &package,
                &path,
                InstalledRuntime::holds_entry_point,
                cancel,
                progress,
            )
            .await?;
        Ok(InstalledRuntime {
            id,
            path,
            version: Some(version.to_owned()),
        })
    }
}

#[must_use]
pub fn version_in(versions: &str, codename: &str) -> Option<String> {
    versions
        .lines()
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| {
            let mut fields = line.split('\t');
            (fields.next()?.trim() == codename)
                .then(|| fields.next().map(str::trim).map(str::to_owned))?
        })
        .filter(|version| !version.is_empty())
}
