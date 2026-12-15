mod error;
mod installer;

pub use error::{Error, Result};
pub use installer::{Installer, Package, Progress, Stage};
