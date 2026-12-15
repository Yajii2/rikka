use rikka_net::Client;
use serde::Deserialize;
use wine_install::Package;

use crate::cpu::CpuLevel;
use crate::error::{Error, Result};
use crate::source::Source;

const GITHUB: &str = "https://api.github.com";

const LISTED: usize = 12;
const SHOWN: usize = 6;

#[derive(Deserialize)]
struct ListedRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    assets: Vec<ListedAsset>,
}

#[derive(Deserialize)]
struct ListedAsset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub source: Source,
    pub tag: String,
    pub title: String,
    pub published: Option<String>,
    pub size: u64,
    pub package: Package,
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0'])
}

pub fn releases_from_json(source: Source, json: &str, level: CpuLevel) -> Result<Vec<Release>> {
    let listed: Vec<ListedRelease> =
        serde_json::from_str(json).map_err(|error| Error::Listing {
            source_name: source.name(),
            error,
        })?;
    Ok(listed
        .into_iter()
        .filter(|release| !release.draft && !release.prerelease && is_plain_name(&release.tag_name))
        .filter_map(|release| {
            let asset = release
                .assets
                .iter()
                .filter(|asset| is_plain_name(&asset.name))
                .filter_map(|asset| {
                    let rank = source.asset_rank(&asset.name, level)?;
                    let sha256 = asset.digest.as_deref()?.strip_prefix("sha256:")?;
                    Some((rank, asset, sha256))
                })
                .max_by_key(|(rank, _, _)| *rank)?;
            let (_, asset, sha256) = asset;
            Some(Release {
                source,
                title: release
                    .name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| release.tag_name.clone()),
                tag: release.tag_name,
                published: release
                    .published_at
                    .map(|stamp| stamp.split('T').next().unwrap_or(&stamp).to_owned()),
                size: asset.size,
                package: Package {
                    url: asset.browser_download_url.clone(),
                    file_name: asset.name.clone(),
                    sha256: sha256.to_ascii_lowercase(),
                },
            })
        })
        .take(SHOWN)
        .collect())
}

#[derive(Clone, Debug)]
pub struct Releases {
    client: Client,
    origin: String,
    level: CpuLevel,
}

impl Releases {
    #[must_use]
    pub fn new(client: Client, origin: impl Into<String>) -> Releases {
        Releases {
            client,
            origin: origin.into(),
            level: CpuLevel::detect(),
        }
    }

    #[must_use]
    pub fn github(client: Client) -> Releases {
        Releases::new(client, GITHUB)
    }

    pub async fn list(&self, source: Source) -> Result<Vec<Release>> {
        let failed = |error| Error::Releases {
            source_name: source.name(),
            error,
        };
        let url = format!(
            "{}/repos/{}/releases?per_page={LISTED}",
            self.origin,
            source.repository()
        );
        let text = self
            .client
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(failed)?
            .error_for_status()
            .await
            .map_err(failed)?
            .text()
            .await
            .map_err(failed)?;
        releases_from_json(source, &text, self.level)
    }
}
