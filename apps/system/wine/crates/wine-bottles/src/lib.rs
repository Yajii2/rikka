mod bottle;
mod bottles;
mod config;
mod dependencies;
mod error;
mod launcher;
mod programs;
mod registry;

pub use bottle::Bottle;
pub use bottles::{Bottles, Listing, sort_by_name};
pub use config::{
    BottleConfig, Display, DllMode, DllOverride, Kind, Language, Overlay, Program, ProgramOrigin,
    Settings, Upscalers, Variable, WindowsVersion,
};
pub use dependencies::{Category, DEPENDENCIES, Dependency};
pub use error::{Error, Result};
pub use launcher::LauncherEntries;
pub use programs::{Discovered, program_name};
pub use wine_pe::IconChoice;
