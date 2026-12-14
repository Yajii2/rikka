use rikka_types::Color;

use crate::overrides::{ColorKey, Overrides};
use crate::palette::Palette;
use crate::tone;
use crate::variant::Variant;

const FIND_HIGHLIGHT_ALPHA: f32 = 0.28;
const FIND_MATCH_ALPHA: f32 = 0.62;
const DEBUG_LINE_ALPHA: f32 = 0.22;
const DIFF_ALPHA: f32 = 0.6;
const LIGHT_CONTAINER_TONE: f32 = 90.0;
const DARK_CONTAINER_TONE: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EditorColor {
    Selection,
    FindMatch,
    FindHighlight,
    DebugLine,
    Inserted,
    Removed,
    GutterAdded,
    GutterModified,
    GutterDeleted,
}

impl EditorColor {
    pub const ALL: [EditorColor; 9] = [
        EditorColor::Selection,
        EditorColor::FindMatch,
        EditorColor::FindHighlight,
        EditorColor::DebugLine,
        EditorColor::Inserted,
        EditorColor::Removed,
        EditorColor::GutterAdded,
        EditorColor::GutterModified,
        EditorColor::GutterDeleted,
    ];

    #[must_use]
    pub fn is_mark(self) -> bool {
        matches!(
            self,
            EditorColor::GutterAdded | EditorColor::GutterModified | EditorColor::GutterDeleted
        )
    }

    fn slot(self) -> usize {
        self as usize
    }
}

impl ColorKey for EditorColor {
    const ALL: &'static [EditorColor] = &EditorColor::ALL;

    fn slug(self) -> &'static str {
        match self {
            EditorColor::Selection => "selection",
            EditorColor::FindMatch => "find-match",
            EditorColor::FindHighlight => "find-highlight",
            EditorColor::DebugLine => "debug-line",
            EditorColor::Inserted => "inserted",
            EditorColor::Removed => "removed",
            EditorColor::GutterAdded => "gutter-added",
            EditorColor::GutterModified => "gutter-modified",
            EditorColor::GutterDeleted => "gutter-deleted",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorColors {
    colors: [Color; EditorColor::ALL.len()],
}

impl EditorColors {
    #[must_use]
    pub fn color(&self, color: EditorColor) -> Color {
        self.colors[color.slot()]
    }

    pub(crate) fn apply(&mut self, declared: &Overrides<EditorColor>) {
        for (color, value) in declared.iter() {
            self.colors[color.slot()] = value;
        }
    }

    pub(crate) fn follow_selection(&mut self, was: Color, now: Color) {
        let selection = &mut self.colors[EditorColor::Selection.slot()];
        if *selection == was {
            *selection = now;
        }
    }

    pub(crate) fn derive(palette: &Palette, variant: Variant) -> EditorColors {
        let container_tone = match variant {
            Variant::Light => LIGHT_CONTAINER_TONE,
            Variant::Dark => DARK_CONTAINER_TONE,
        };
        let diff_fill =
            |status: Color| tone::with_tone(status, container_tone).with_alpha(DIFF_ALPHA);
        let colors = EditorColor::ALL.map(|color| match color {
            EditorColor::Selection => palette.selection,
            EditorColor::FindMatch => palette.warning.with_alpha(FIND_MATCH_ALPHA),
            EditorColor::FindHighlight => palette.warning.with_alpha(FIND_HIGHLIGHT_ALPHA),
            EditorColor::DebugLine => palette.warning.with_alpha(DEBUG_LINE_ALPHA),
            EditorColor::Inserted => diff_fill(palette.success),
            EditorColor::Removed => diff_fill(palette.danger),
            EditorColor::GutterAdded => palette.success,
            EditorColor::GutterModified => palette.warning,
            EditorColor::GutterDeleted => palette.danger,
        });
        EditorColors { colors }
    }
}
