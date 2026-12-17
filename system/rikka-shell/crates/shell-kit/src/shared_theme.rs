use rikka_theme::Theme;

use crate::tracked::Tracked;

#[derive(Clone, Debug, Default)]
pub struct SharedTheme {
    theme: Tracked<Theme>,
}

impl SharedTheme {
    pub fn theme(&self) -> Theme {
        self.theme.get()
    }

    pub fn set(&self, theme: Theme) {
        self.theme.set(theme);
    }

    pub fn take_moved(&self) -> bool {
        self.theme.take_moved()
    }
}
