use std::io::{self, Write};
use std::path::{Path, PathBuf};

use cli_command::AppCommand;
use rikka_app_manifest::{Manifest, Registration};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::printer::{Printer, Report};
use crate::table::Table;

const SHARE: &str = "share";

pub(super) fn run(command: AppCommand, printer: Printer) -> Result<()> {
    match command {
        AppCommand::Install {
            manifest,
            prefix,
            command,
        } => {
            let manifest = read(&manifest)?;
            let command = match command {
                Some(command) => command,
                None => manifest
                    .command()
                    .map(<[String]>::to_vec)
                    .ok_or_else(|| Error::NoCommand(manifest.id().to_owned()))?,
            };
            Registration::new(&manifest, &command).install(&data_dir(prefix)?)?;
            Ok(())
        }
        AppCommand::Uninstall { manifest, prefix } => {
            let manifest = read(&manifest)?;
            Registration::new(&manifest, &[]).uninstall(&data_dir(prefix)?)?;
            Ok(())
        }
        AppCommand::List => printer.report(&Installed(
            rikka_app_manifest::installed()
                .iter()
                .map(|manifest| Listed {
                    id: manifest.id().to_owned(),
                    name: manifest.name().default_text().to_owned(),
                })
                .collect(),
        )),
    }
}

fn read(path: &Path) -> Result<Manifest> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadManifest {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Manifest::parse(&text)?)
}

fn data_dir(prefix: Option<PathBuf>) -> Result<PathBuf> {
    match prefix {
        Some(prefix) => Ok(prefix.join(SHARE)),
        None => rikka_dirs::data_home().ok_or(Error::NoDataFolder),
    }
}

#[derive(Serialize)]
struct Listed {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(transparent)]
struct Installed(Vec<Listed>);

impl Report for Installed {
    fn write_text(&self, out: &mut dyn Write) -> io::Result<()> {
        let mut table = Table::new(["ID", "NAME"]);
        for listed in &self.0 {
            table.row([listed.id.clone(), listed.name.clone()]);
        }
        table.write(out)
    }
}
