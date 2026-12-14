use ade_thread::{PasswordAsk, Response, Secret};
use rikka_ui::TextDocument;

#[derive(Debug)]
pub struct PasswordForm {
    id: u64,
    ask: PasswordAsk,
    value: TextDocument,
    shown: bool,
    remember: bool,
}

impl PasswordForm {
    pub(crate) fn new(id: u64, ask: PasswordAsk) -> PasswordForm {
        PasswordForm {
            id,
            ask,
            value: TextDocument::new(""),
            shown: false,
            remember: true,
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn reveal(&mut self) {
        self.shown = !self.shown;
    }

    pub fn remember(&mut self, remember: bool) {
        self.remember = remember;
    }

    pub(crate) fn ask(&self) -> &PasswordAsk {
        &self.ask
    }

    pub(crate) fn value(&self) -> &TextDocument {
        &self.value
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.shown
    }

    pub(crate) fn remembers(&self) -> bool {
        self.remember
    }

    pub(crate) fn is_filled(&self) -> bool {
        !self.value.text().is_empty()
    }

    pub(crate) fn into_response(self) -> Response {
        let password = Secret::new(self.value.text());
        self.value.set_text("");
        Response::Password {
            password,
            remember: self.remember,
        }
    }
}
