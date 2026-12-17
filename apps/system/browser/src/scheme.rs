use std::cell::Cell;

use rikka_appearance::Appearance;
use rikka_theme::Theme;

use crate::browser::Browser;
use browser_model::ProfileKey;

#[derive(Debug)]
pub(crate) struct SessionScheme {
    dark: Cell<bool>,
}

impl SessionScheme {
    pub(crate) fn new() -> SessionScheme {
        SessionScheme {
            dark: Cell::new(Appearance::current().theme().is_dark()),
        }
    }
}

pub(crate) fn private_theme() -> Theme {
    Theme::dark()
}

impl Browser {
    pub(crate) fn pages_dark(&self, key: ProfileKey) -> bool {
        match key {
            ProfileKey::Private => private_theme().is_dark(),
            ProfileKey::Persistent(_) => self.scheme().dark.get(),
        }
    }

    pub(crate) fn follow_theme(&self, theme: &Theme) {
        let dark = theme.is_dark();
        if self.scheme().dark.replace(dark) == dark {
            return;
        }
        for (key, runtime) in self.live_engines() {
            runtime.set_preferences(&self.web_preferences(key));
        }
    }
}
