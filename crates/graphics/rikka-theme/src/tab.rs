use crate::corner::Corner;
use crate::typography::Typography;

pub const PADDING: f32 = 4.0;

pub const MAX_WIDTH: f32 = 240.0;

pub const MIN_RATIO: f32 = 3.0;

pub const CLOSE_TARGET: f32 = 3.0;

pub const SEPARATOR_HEIGHT: f32 = 0.55;

pub const CAPTION_GAP: f32 = 6.0;

pub const CAPTION_ICON: f32 = 16.0;

pub const CAPTION_RADIUS: f32 = Corner::Item.radius();

pub const RUN_GAP: f32 = 8.0;

const CAPTION_FONT_SCALE: f32 = 0.88;

#[must_use]
pub fn caption_font_size(typography: &Typography) -> f32 {
    typography.body_size * CAPTION_FONT_SCALE
}

#[must_use]
pub const fn min_width(icon: f32, gap: f32) -> f32 {
    (icon + gap * 2.0) * MIN_RATIO
}
