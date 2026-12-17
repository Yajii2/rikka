use std::collections::BTreeMap;

use rikka_settings::{Constraint, Key, Schema, Value};
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::icon::Icon;
use crate::localized::Localized;

pub const LANGUAGE_KEY: &str = "language";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    id: String,
    name: Localized,
    #[serde(default)]
    summary: Option<Localized>,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    command: Option<Vec<String>>,
    #[serde(default)]
    settings: Vec<SettingDocument>,
    #[serde(default)]
    actions: Vec<Action>,
    #[serde(default)]
    file_types: Vec<FileType>,
    #[serde(default)]
    uri_schemes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingDocument {
    key: String,
    default: Value,
    #[serde(default)]
    summary: Option<Localized>,
    #[serde(default)]
    minimum: Option<Value>,
    #[serde(default)]
    maximum: Option<Value>,
    #[serde(default)]
    choices: Option<Vec<Value>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    id: String,
    name: Localized,
    #[serde(default)]
    icon: Option<String>,
}

impl Action {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &Localized {
        &self.name
    }

    #[must_use]
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileRole {
    #[default]
    Editor,
    Viewer,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileType {
    mime_type: String,
    #[serde(default)]
    name: Option<Localized>,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    role: FileRole,
}

impl FileType {
    #[must_use]
    pub fn mime_type(&self) -> &str {
        &self.mime_type
    }

    #[must_use]
    pub fn name(&self) -> Option<&Localized> {
        self.name.as_ref()
    }

    #[must_use]
    pub fn extensions(&self) -> &[String] {
        &self.extensions
    }

    #[must_use]
    pub fn role(&self) -> FileRole {
        self.role
    }
}

#[derive(Clone, Debug)]
pub struct Manifest {
    text: String,
    id: String,
    name: Localized,
    summary: Option<Localized>,
    icon: Icon,
    categories: Vec<String>,
    keywords: Vec<String>,
    command: Option<Vec<String>>,
    settings: Schema,
    setting_summaries: BTreeMap<String, Localized>,
    actions: Vec<Action>,
    file_types: Vec<FileType>,
    uri_schemes: Vec<String>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest> {
        let document: Document = toml::from_str(text)?;
        check_id(&document.id)?;
        document.name.check("name")?;
        if let Some(summary) = &document.summary {
            summary.check("summary")?;
        }
        let icon = Icon::new(document.icon.as_deref(), document.color.as_deref())?;
        for (index, category) in document.categories.iter().enumerate() {
            check_word(&format!("categories[{index}]"), category)?;
        }
        if let Some(command) = &document.command
            && command.first().is_none_or(|program| program.is_empty())
        {
            return Err(Error::invalid("command", "names no program"));
        }
        let (settings, setting_summaries) = settings(&document.id, document.settings)?;
        check_actions(&document.actions)?;
        check_file_types(&document.file_types)?;
        for (index, scheme) in document.uri_schemes.iter().enumerate() {
            check_scheme(&format!("uri_schemes[{index}]"), scheme)?;
        }
        Ok(Manifest {
            text: text.to_owned(),
            id: document.id,
            name: document.name,
            summary: document.summary,
            icon,
            categories: document.categories,
            keywords: document.keywords,
            command: document.command,
            settings,
            setting_summaries,
            actions: document.actions,
            file_types: document.file_types,
            uri_schemes: document.uri_schemes,
        })
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &Localized {
        &self.name
    }

    #[must_use]
    pub fn summary(&self) -> Option<&Localized> {
        self.summary.as_ref()
    }

    #[must_use]
    pub fn icon(&self) -> &Icon {
        &self.icon
    }

    #[must_use]
    pub fn categories(&self) -> &[String] {
        &self.categories
    }

    #[must_use]
    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }

    #[must_use]
    pub fn command(&self) -> Option<&[String]> {
        self.command.as_deref()
    }

    #[must_use]
    pub fn settings(&self) -> &Schema {
        &self.settings
    }

    #[must_use]
    pub fn setting_summary(&self, key: &str) -> Option<&Localized> {
        self.setting_summaries.get(key)
    }

    #[must_use]
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    #[must_use]
    pub fn file_types(&self) -> &[FileType] {
        &self.file_types
    }

    #[must_use]
    pub fn uri_schemes(&self) -> &[String] {
        &self.uri_schemes
    }
}

pub fn settings_domain(id: &str) -> String {
    id.to_ascii_lowercase()
}

/// The settings of an application without a manifest: only its language.
pub fn bare_settings(id: &str) -> Result<Schema> {
    check_id(id)?;
    Ok(settings(id, Vec::new())?.0)
}

pub(crate) fn check_id(id: &str) -> Result<()> {
    let parts: Vec<&str> = id.split('.').collect();
    let valid = id.len() <= 255
        && parts.len() >= 2
        && parts.iter().all(|part| {
            part.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
                && part
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
        });
    match valid {
        true => Ok(()),
        false => Err(Error::invalid(
            "id",
            format!("`{id}` is not a reverse-DNS application id such as `org.example.Notes`"),
        )),
    }
}

fn check_word(field: &str, word: &str) -> Result<()> {
    match !word.is_empty()
        && word
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        true => Ok(()),
        false => Err(Error::invalid(
            field,
            format!("`{word}` holds letters, digits and dashes only"),
        )),
    }
}

fn settings(
    id: &str,
    declared: Vec<SettingDocument>,
) -> Result<(Schema, BTreeMap<String, Localized>)> {
    let mut schema = Schema::new(settings_domain(id))
        .key(Key::string(LANGUAGE_KEY, "").summary("The application's language"));
    let mut summaries = BTreeMap::new();
    for setting in declared {
        let field = format!("settings.{}", setting.key);
        if setting.key == LANGUAGE_KEY {
            return Err(Error::invalid(
                field,
                "is reserved for the application's language",
            ));
        }
        let mut key = match setting.default {
            Value::Bool(value) => Key::bool(&setting.key, value),
            Value::Int(value) => Key::int(&setting.key, value),
            Value::Float(value) => Key::float(&setting.key, value),
            Value::String(value) => Key::string(&setting.key, value),
            Value::List(values) => Key::list(&setting.key, values),
            Value::Table(values) => Key::table(&setting.key, values),
        };
        if let Some(summary) = setting.summary {
            summary.check(&format!("{field}.summary"))?;
            key = key.summary(summary.default_text());
            summaries.insert(setting.key.clone(), summary);
        }
        match (setting.minimum, setting.maximum, setting.choices) {
            (None, None, None) => {}
            (Some(min), Some(max), None) => key = key.range(Constraint::Range { min, max }),
            (None, None, Some(choices)) => key = key.choices(choices),
            (Some(_), None, _) | (None, Some(_), _) => {
                return Err(Error::invalid(
                    field,
                    "sets `minimum` and `maximum` together",
                ));
            }
            (Some(_), Some(_), Some(_)) => {
                return Err(Error::invalid(field, "sets either a range or choices"));
            }
        }
        schema = schema.key(key);
    }
    schema.validate()?;
    Ok((schema, summaries))
}

fn check_actions(actions: &[Action]) -> Result<()> {
    for (index, action) in actions.iter().enumerate() {
        let field = format!("actions[{index}]");
        check_word(&format!("{field}.id"), &action.id)?;
        action.name.check(&format!("{field}.name"))?;
        if let Some(icon) = &action.icon {
            Icon::check_symbol(&format!("{field}.icon"), icon)?;
        }
        if actions[..index]
            .iter()
            .any(|earlier| earlier.id == action.id)
        {
            return Err(Error::invalid(
                field,
                format!("repeats the id `{}`", action.id),
            ));
        }
    }
    Ok(())
}

fn check_file_types(file_types: &[FileType]) -> Result<()> {
    for (index, file_type) in file_types.iter().enumerate() {
        let field = format!("file_types[{index}]");
        let valid_type = file_type
            .mime_type
            .split_once('/')
            .is_some_and(|(kind, subtype)| {
                !kind.is_empty() && !subtype.is_empty() && !subtype.contains('/')
            });
        if !valid_type {
            return Err(Error::invalid(
                format!("{field}.mime_type"),
                format!(
                    "`{}` is not a MIME type such as `text/markdown`",
                    file_type.mime_type
                ),
            ));
        }
        if let Some(name) = &file_type.name {
            name.check(&format!("{field}.name"))?;
        }
        for (position, extension) in file_type.extensions.iter().enumerate() {
            let valid = !extension.is_empty()
                && extension
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character));
            if !valid {
                return Err(Error::invalid(
                    format!("{field}.extensions[{position}]"),
                    format!("`{extension}` is an extension without its dot, such as `md`"),
                ));
            }
        }
        if !file_type.extensions.is_empty() && file_type.name.is_none() {
            return Err(Error::invalid(
                field,
                "a type with extensions needs a `name`",
            ));
        }
    }
    Ok(())
}

fn check_scheme(field: &str, scheme: &str) -> Result<()> {
    let valid = scheme.starts_with(|first: char| first.is_ascii_lowercase())
        && scheme.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || "+-.".contains(character)
        });
    match valid {
        true => Ok(()),
        false => Err(Error::invalid(
            field,
            format!("`{scheme}` is not a lowercase URI scheme"),
        )),
    }
}
