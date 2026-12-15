use std::path::{Path, PathBuf};

use music_core::{Cookie, Result, keep_secret, kept_secret, renew_secret};
use rikka_innertube::{Cookies, Jar, Keep, Keeping};

const KIND: &str = "cookies";
const LABEL: &str = "YouTube Music sign-in";

struct Keyring {
    folder: PathBuf,
}

impl Keep for Keyring {
    fn keep(&self, cookies: Cookies) -> Keeping {
        let folder = self.folder.clone();
        Box::pin(async move {
            if let Err(error) = renew_secret(&folder, KIND, LABEL, &cookies).await {
                tracing::warn!("failed to save YouTube cookies: {error}");
            }
        })
    }
}

pub(crate) async fn fill(folder: &Path, cookies: &[Cookie]) -> Result<Jar> {
    let saved: Cookies = cookies
        .iter()
        .filter(|cookie| !cookie.name.is_empty())
        .map(|cookie| (cookie.name.clone(), cookie.value.clone()))
        .collect();
    let jar = Jar::new(saved.clone(), keyring(folder))?;
    keep_secret(folder, KIND, LABEL, &saved).await?;
    Ok(jar)
}

pub(crate) async fn open(folder: &Path) -> Result<Option<Jar>> {
    match kept_secret::<Cookies>(folder, KIND).await? {
        Some(cookies) => Ok(Some(Jar::new(cookies, keyring(folder))?)),
        None => Ok(None),
    }
}

fn keyring(folder: &Path) -> Keyring {
    Keyring {
        folder: folder.to_owned(),
    }
}
