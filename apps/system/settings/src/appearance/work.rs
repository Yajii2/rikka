use std::path::{Path, PathBuf};

use rikka_app::prelude::*;
use rikka_dialog::{Chooser, ChooserResponse, Filter};
use rikka_theme::{MaterialYou, ThemeRegistry, ThemeSpec, UserThemes};
use settings_themes::import::{self, Format};

use crate::appearance::component::Appearance;
use crate::notice::acting_notice;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Report {
    Unreadable(String),
    Unsaved(String),
    Unexported(String),
    Undeletable(String),
}

pub(super) fn notice(report: Option<&Report>) -> Option<Element> {
    let (key, reason) = match report? {
        Report::Unreadable(reason) => ("settings.appearance.reports.unreadable", reason),
        Report::Unsaved(reason) => ("settings.appearance.reports.unsaved", reason),
        Report::Unexported(reason) => ("settings.appearance.reports.unexported", reason),
        Report::Undeletable(reason) => ("settings.appearance.reports.undeletable", reason),
    };
    Some(acting_notice(
        MaterialSymbol::ERROR,
        palette().warning,
        tr!(key, reason = reason.as_str()),
        tr!("settings.appearance.reports.dismiss"),
        Appearance::dismiss_report,
    ))
}

pub(super) fn import<M>(
    landed: impl IntoHandler<(Result<Option<ThemeSpec>, String>,), (), M> + 'static,
) {
    let filter = Format::EXTENSIONS
        .iter()
        .flat_map(|(_, extensions)| extensions.iter())
        .fold(
            Filter::named(tr!("settings.appearance.import.filter").to_string()),
            |filter, extension| filter.pattern(format!("*.{extension}")),
        );
    let chooser = Chooser::open(tr!("settings.appearance.import.title").to_string())
        .parent(window_identifier())
        .accept_label(tr!("settings.appearance.import.accept").to_string())
        .filter(filter);
    spawn_blocking(
        move || match chooser.run() {
            Ok(ChooserResponse::Files(files)) => match files.first() {
                Some(file) => read(file).map(Some),
                None => Ok(None),
            },
            Ok(ChooserResponse::Cancelled) => Ok(None),
            Err(error) => Err(error.to_string()),
        },
        landed,
    );
}

fn read(file: &Path) -> Result<ThemeSpec, String> {
    let source = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    if file
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(UserThemes::EXTENSION))
    {
        let mut spec = ThemeSpec::from_toml_str(&source).map_err(|error| error.to_string())?;
        UserThemes::PLACEHOLDER_SLUG.clone_into(&mut spec.slug);
        return Ok(spec);
    }
    import::import(file, &source)
        .map_err(|error| error.to_string())?
        .spec(UserThemes::PLACEHOLDER_SLUG)
        .map_err(|error| error.to_string())
}

pub(super) fn export(spec: ThemeSpec) {
    let chooser = Chooser::save(tr!("settings.appearance.export.title").to_string())
        .parent(window_identifier())
        .accept_label(tr!("settings.appearance.export.accept").to_string())
        .current_name(format!("{}.{}", file_stem(&spec), UserThemes::EXTENSION))
        .filter(
            Filter::named(tr!("settings.appearance.export.filter").to_string())
                .pattern(format!("*.{}", UserThemes::EXTENSION)),
        );
    spawn_blocking(
        move || match chooser.run() {
            Ok(ChooserResponse::Files(files)) => match files.first() {
                Some(file) => {
                    rikka_fs::replace(file, spec.to_toml()).map_err(|error| error.to_string())
                }
                None => Ok(()),
            },
            Ok(ChooserResponse::Cancelled) => Ok(()),
            Err(error) => Err(error.to_string()),
        },
        |appearance: &mut Appearance, written: Result<(), String>| {
            if let Err(reason) = written {
                appearance.report(Report::Unexported(reason));
            }
        },
    );
}

fn file_stem(spec: &ThemeSpec) -> String {
    let stem: String = spec
        .name
        .chars()
        .filter(|character| !matches!(character, '/' | '\\' | '\0') && !character.is_control())
        .collect();
    match stem.trim().is_empty() {
        true => spec.slug.clone(),
        false => stem.trim().to_owned(),
    }
}

pub(super) fn save<M>(
    spec: ThemeSpec,
    file: Option<PathBuf>,
    landed: impl IntoHandler<(Result<(ThemeSpec, PathBuf), String>,), (), M> + 'static,
) {
    spawn_blocking(
        move || {
            let themes = UserThemes::open().map_err(|error| error.to_string())?;
            let mut spec = spec;
            if file.is_none() {
                let registry = ThemeRegistry::discover(MaterialYou::default())
                    .map_err(|error| error.to_string())?;
                spec.slug = themes.free_slug(&spec.name, &registry);
            }
            let path = themes
                .save(&spec, file.as_deref())
                .map_err(|error| error.to_string())?;
            Ok((spec, path))
        },
        landed,
    );
}

pub(super) fn remove<M>(
    file: PathBuf,
    landed: impl IntoHandler<(Result<(), String>,), (), M> + 'static,
) {
    spawn_blocking(
        move || {
            UserThemes::open()
                .and_then(|themes| themes.remove(&file))
                .map_err(|error| error.to_string())
        },
        landed,
    );
}
