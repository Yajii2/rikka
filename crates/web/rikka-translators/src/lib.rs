mod adapters;
mod engine;
mod failure;
mod google;
mod microsoft;
mod targets;

pub use engine::Engine;
pub use failure::failure_label;
pub use targets::{Targets, interface_language};

pub static CATALOGS: &[(&str, &str)] = rikka_i18n::catalogs!();
