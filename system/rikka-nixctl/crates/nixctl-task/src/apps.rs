use rikka_nix::{Distribution, Document, Module};

use crate::error::{Error, Result};
use crate::files::read_if_exists;
use crate::owner::Owner;
use crate::site::Site;

pub(crate) fn drop_unoffered(site: &Site) -> Result<()> {
    let distribution = Distribution::read(&site.catalog)?;

    let path = site.modules.join(Module::Apps.file_name());
    let owner = Owner::of(&site.modules).map_err(|source| Error::Read {
        path: site.modules.display().to_string(),
        source,
    })?;
    let Some(original) = owner
        .act(|| read_if_exists(&path))
        .map_err(|source| Error::Read {
            path: path.display().to_string(),
            source,
        })?
    else {
        return Ok(());
    };

    let mut apps = Document::parse(&original).map_err(rikka_nix::Error::from)?;
    distribution.drop_unoffered(&mut apps)?;
    if apps.source() == original {
        return Ok(());
    }
    owner
        .act(|| rikka_fs::replace(&path, apps.source()))
        .map_err(|source| Error::Write {
            path: path.display().to_string(),
            source,
        })
}
