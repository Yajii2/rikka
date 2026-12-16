use std::path::Path;

use anyhow::Result;

use crate::committed;

const PALETTES: &str = "//crates/graphics/rikka-theme:palettes";

pub(crate) fn regenerate(workspace: &Path) -> Result<()> {
    committed::refresh(workspace, &[PALETTES])
}
