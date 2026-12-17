use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use rikka_i18n::Locale;
use rikka_xdg::{DesktopAction, DesktopFile};

use super::{LaunchFlag, Registration};
use crate::error::{Error, Result};
use crate::localized::Localized;
use crate::manifest::Manifest;

const MIME_DATABASE: &str = "update-mime-database";
const DESKTOP_DATABASE: &str = "update-desktop-database";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredFile {
    pub path: PathBuf,
    pub contents: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Database {
    Mime,
    Desktop,
}

impl Registration<'_> {
    pub fn files(&self) -> Result<Vec<RegisteredFile>> {
        let manifest = self.manifest;
        let id = manifest.id();
        let mut files = vec![
            file(
                format!("applications/{id}.desktop"),
                self.desktop_entry().to_string(),
            ),
            file(format!("dbus-1/services/{id}.service"), self.bus_service()),
            file(
                format!("icons/hicolor/scalable/apps/{id}.svg"),
                manifest.icon().svg()?,
            ),
            RegisteredFile {
                path: self.manifest_path(),
                contents: manifest.text().as_bytes().to_vec(),
            },
        ];
        if let Some(types) = mime_types(manifest) {
            files.push(file(format!("mime/packages/{id}.xml"), types));
        }
        Ok(files)
    }

    pub fn install(&self, data_dir: &Path) -> Result<bool> {
        let mut changed = false;
        let mut refreshed = Vec::new();
        for registered in self.files()? {
            let path = data_dir.join(&registered.path);
            if std::fs::read(&path).is_ok_and(|current| current == registered.contents) {
                continue;
            }
            changed = true;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|source| Error::Write {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            rikka_fs::replace(&path, &registered.contents).map_err(|source| Error::Write {
                path: path.clone(),
                source,
            })?;
            refreshed.extend(database_of(&registered.path));
        }
        refreshed.dedup();
        for database in refreshed {
            refresh(database, data_dir);
        }
        Ok(changed)
    }

    pub fn uninstall(&self, data_dir: &Path) -> Result<()> {
        let mut refreshed = Vec::new();
        for registered in self.files()? {
            let path = data_dir.join(&registered.path);
            match std::fs::remove_file(&path) {
                Ok(()) => refreshed.extend(database_of(&registered.path)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => return Err(Error::Write { path, source }),
            }
        }
        refreshed.dedup();
        for database in refreshed {
            refresh(database, data_dir);
        }
        Ok(())
    }

    fn desktop_entry(&self) -> DesktopFile {
        let manifest = self.manifest;
        let mut entry = DesktopFile::new(manifest.name().default_text(), self.command)
            .opens_uris()
            .icon(manifest.id())
            .categories(manifest.categories())
            .keywords(manifest.keywords())
            .startup_wm_class(manifest.id())
            .dbus_activatable(true);
        for (tag, name) in manifest.name().translations() {
            entry = entry.name_in(&desktop_locale(tag), name);
        }
        if let Some(summary) = manifest.summary() {
            entry = entry.comment(summary.default_text());
            for (tag, text) in summary.translations() {
                entry = entry.comment_in(&desktop_locale(tag), text);
            }
        }
        let handled: Vec<String> = manifest
            .file_types()
            .iter()
            .map(|file_type| file_type.mime_type().to_owned())
            .chain(
                manifest
                    .uri_schemes()
                    .iter()
                    .map(|scheme| format!("x-scheme-handler/{scheme}")),
            )
            .collect();
        if !handled.is_empty() {
            entry = entry.mime_types(&handled);
        }
        for action in manifest.actions() {
            let argv = self.command_with(LaunchFlag::Action(action.id()));
            let mut written = DesktopAction::new(action.id(), action.name().default_text(), &argv);
            for (tag, name) in action.name().translations() {
                written = written.name_in(&desktop_locale(tag), name);
            }
            if let Some(icon) = action.icon() {
                written = written.icon(icon);
            }
            entry = entry.action(written);
        }
        entry
    }

    fn bus_service(&self) -> String {
        let exec = self
            .command_with(LaunchFlag::Service)
            .iter()
            .map(|argument| shell_quoted(argument))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "[D-BUS Service]\nName={}\nExec={exec}\n",
            self.manifest.id()
        )
    }
}

#[must_use]
pub fn is_installed_system_wide(id: &str) -> bool {
    let entry = format!("applications/{id}.desktop");
    rikka_dirs::data_dirs()
        .iter()
        .any(|dir| dir.join(&entry).is_file())
}

fn file(path: String, contents: String) -> RegisteredFile {
    RegisteredFile {
        path: PathBuf::from(path),
        contents: contents.into_bytes(),
    }
}

fn database_of(path: &Path) -> Option<Database> {
    match path.components().next()?.as_os_str().to_str()? {
        "mime" => Some(Database::Mime),
        "applications" => Some(Database::Desktop),
        _ => None,
    }
}

fn refresh(database: Database, data_dir: &Path) {
    let (program, folder) = match database {
        Database::Mime => (MIME_DATABASE, data_dir.join("mime")),
        Database::Desktop => (DESKTOP_DATABASE, data_dir.join("applications")),
    };
    match Command::new(program).arg(&folder).status() {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!("{program} {} failed: {status}", folder.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!("{program} is not installed");
        }
        Err(error) => tracing::warn!("failed to run {program}: {error}"),
    }
}

fn desktop_locale(locale: &Locale) -> String {
    locale.to_string().replace('-', "_")
}

fn shell_quoted(argument: &str) -> String {
    let plain = !argument.is_empty()
        && argument
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "/._-+=:,@%".contains(character));
    if plain {
        return argument.to_owned();
    }
    let mut quoted = String::from("'");
    for character in argument.chars() {
        match character {
            '\'' => quoted.push_str("'\\''"),
            character => quoted.push(character),
        }
    }
    quoted.push('\'');
    quoted
}

fn mime_types(manifest: &Manifest) -> Option<String> {
    let declared: Vec<_> = manifest
        .file_types()
        .iter()
        .filter(|file_type| !file_type.extensions().is_empty())
        .collect();
    if declared.is_empty() {
        return None;
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n",
    );
    for file_type in declared {
        let _ = writeln!(
            xml,
            "  <mime-type type=\"{}\">",
            xml_escaped(file_type.mime_type())
        );
        if let Some(name) = file_type.name() {
            write_comments(&mut xml, name);
        }
        for extension in file_type.extensions() {
            let _ = writeln!(xml, "    <glob pattern=\"*.{}\"/>", xml_escaped(extension));
        }
        xml.push_str("  </mime-type>\n");
    }
    xml.push_str("</mime-info>\n");
    Some(xml)
}

fn write_comments(xml: &mut String, name: &Localized) {
    let _ = writeln!(
        xml,
        "    <comment>{}</comment>",
        xml_escaped(name.default_text())
    );
    for (locale, text) in name.translations() {
        let _ = writeln!(
            xml,
            "    <comment xml:lang=\"{}\">{}</comment>",
            xml_escaped(&locale.to_string()),
            xml_escaped(text)
        );
    }
}

fn xml_escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            character => escaped.push(character),
        }
    }
    escaped
}
