use zbus::{OwnedVariant, Type, Variant};

use crate::icon::{Icon, RawPixmap};

#[derive(Clone, Debug, Type, Variant, OwnedVariant, serde::Serialize)]
pub(crate) struct RawTooltip {
    pub(crate) icon_name: String,
    pub(crate) icon_pixmap: Vec<RawPixmap>,
    pub(crate) title: String,
    pub(crate) description: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tooltip {
    pub icon: Option<Icon>,
    pub title: String,
    pub description: String,
}

impl Tooltip {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.description.is_empty()
    }
}
