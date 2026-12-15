use std::path::{Path, PathBuf};
use std::sync::Arc;

use rikka_archive::{ExtractOptions, LinkTargets};
use rikka_net::{CancelToken, Checksum, Client, Flow};

use crate::error::{Error, Result};

const STAGING: &str = ".staging-";
const RETIRED: &str = ".retired-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    pub file_name: String,
    pub sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Downloading,
    Unpacking,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    pub fraction: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Installer {
    client: Client,
    downloads: PathBuf,
}

impl Installer {
    #[must_use]
    pub fn new(client: Client, downloads: impl Into<PathBuf>) -> Installer {
        Installer {
            client,
            downloads: downloads.into(),
        }
    }

    pub async fn install(
        &self,
        package: &Package,
        into: &Path,
        holds: impl Fn(&Path) -> bool + Send + 'static,
        cancel: CancelToken,
        progress: impl Fn(Progress) + Send + Sync + 'static,
    ) -> Result<()> {
        let progress = Arc::new(progress);
        let archive = self
            .download(package, &cancel, Arc::clone(&progress))
            .await?;
        let name = package.file_name.clone();
        let into = into.to_path_buf();
        let unpacked = tokio::task::spawn_blocking(move || {
            unpack(&archive, &into, &name, holds, &cancel, &*progress)?;
            if let Err(error) = std::fs::remove_file(&archive) {
                tracing::warn!("failed to remove {}: {error}", archive.display());
            }
            Ok(())
        })
        .await;
        match unpacked {
            Ok(result) => result,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    }

    async fn download(
        &self,
        package: &Package,
        cancel: &CancelToken,
        progress: Arc<impl Fn(Progress) + Send + Sync + 'static>,
    ) -> Result<PathBuf> {
        let failed = |source| Error::Download {
            name: package.file_name.clone(),
            source,
        };
        std::fs::create_dir_all(&self.downloads).map_err(|source| Error::Place {
            path: self.downloads.clone(),
            source,
        })?;
        let checksum = Checksum::sha256(&package.sha256).map_err(failed)?;
        let destination = self.downloads.join(&package.file_name);
        let result = self
            .client
            .download(package.url.as_str(), &destination)
            .checksum(checksum)
            .resume(true)
            .cancel_token(cancel.clone())
            .on_progress(move |shown| {
                progress(Progress {
                    stage: Stage::Downloading,
                    fraction: shown.fraction(),
                });
                Flow::Continue
            })
            .start()
            .await;
        match result {
            Ok(_) => Ok(destination),
            Err(rikka_net::Error::Cancelled) => Err(Error::Cancelled),
            Err(error) => Err(failed(error)),
        }
    }
}

fn unpack(
    archive: &Path,
    into: &Path,
    name: &str,
    holds: impl Fn(&Path) -> bool,
    cancel: &CancelToken,
    progress: &dyn Fn(Progress),
) -> Result<()> {
    let parent = into.parent().unwrap_or(Path::new("."));
    let leaf = into
        .file_name()
        .map(|leaf| leaf.to_string_lossy().into_owned())
        .unwrap_or_default();
    let staging = parent.join(format!("{STAGING}{leaf}"));
    let place = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Error::Place { path, source }
    };
    remove_tree(&staging).map_err(place(&staging))?;
    std::fs::create_dir_all(&staging).map_err(place(&staging))?;
    let options = ExtractOptions::new()
        .link_targets(LinkTargets::Verbatim)
        .cancel_token(cancel.clone())
        .on_progress(|shown| {
            progress(Progress {
                stage: Stage::Unpacking,
                fraction: shown.fraction(),
            });
            Flow::Continue
        });
    let extracted = rikka_archive::extract_with(archive, &staging, options);
    if let Err(error) = extracted {
        let _ = remove_tree(&staging);
        return Err(match error {
            rikka_archive::Error::Cancelled => Error::Cancelled,
            source => Error::Unpack {
                name: name.to_owned(),
                source,
            },
        });
    }
    let root = single_folder(&staging).unwrap_or_else(|| staging.clone());
    if !holds(&root) {
        let _ = remove_tree(&staging);
        return Err(Error::Layout {
            name: name.to_owned(),
        });
    }
    let retired = parent.join(format!("{RETIRED}{leaf}"));
    let swapped = swap(&root, into, &retired);
    if swapped.is_err() {
        let _ = remove_tree(&staging);
    }
    swapped?;
    for leftover in [&staging, &retired] {
        if let Err(error) = remove_tree(leftover) {
            tracing::warn!("failed to remove {}: {error}", leftover.display());
        }
    }
    Ok(())
}

fn swap(root: &Path, into: &Path, retired: &Path) -> Result<()> {
    let place = |path: &Path| {
        let path = path.to_path_buf();
        move |source| Error::Place { path, source }
    };
    remove_tree(retired).map_err(place(retired))?;
    let replacing = into.symlink_metadata().is_ok();
    if replacing {
        std::fs::rename(into, retired).map_err(place(into))?;
    }
    let placed = rikka_fs::rename_new(root, into);
    if placed.is_err()
        && replacing
        && let Err(error) = std::fs::rename(retired, into)
    {
        tracing::warn!("failed to restore {}: {error}", into.display());
    }
    placed.map_err(place(into))
}

fn single_folder(folder: &Path) -> Option<PathBuf> {
    let mut entries = std::fs::read_dir(folder).ok()?;
    let only = entries.next()?.ok()?;
    if entries.next().is_some() || !only.file_type().ok()?.is_dir() {
        return None;
    }
    Some(only.path())
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
