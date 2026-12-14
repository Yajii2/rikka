use rikka_theme::{EditorColor, Theme};
use rikka_types::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marking {
    pub rest: Color,
    pub current: Color,
}

impl Marking {
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        let editor = theme.editor();
        Self {
            rest: editor.color(EditorColor::FindHighlight),
            current: editor.color(EditorColor::FindMatch),
        }
    }

    #[must_use]
    pub fn color(self, current: bool) -> Color {
        match current {
            true => self.current,
            false => self.rest,
        }
    }
}
