mod error;
mod parse;
mod section;

pub use error::{Error, Result};
pub use parse::parse;
pub use section::{Section, Value};
