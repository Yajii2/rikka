mod error;
mod icon;
mod installed;
mod localized;
mod manifest;
mod registration;

pub use error::{Error, Result};
pub use icon::Icon;
pub use installed::{installed, installed_manifest};
pub use localized::Localized;
pub use manifest::{
    Action, FileRole, FileType, LANGUAGE_KEY, Manifest, bare_settings, settings_domain,
};
pub use registration::{LaunchFlag, Registration};
#[cfg(unix)]
pub use registration::{RegisteredFile, is_installed_system_wide};
