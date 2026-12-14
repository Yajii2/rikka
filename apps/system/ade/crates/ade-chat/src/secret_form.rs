use ade_thread::{Response, Secret, SecretAsk};
use rikka_ui::TextDocument;

#[derive(Debug)]
pub struct SecretForm {
    id: u64,
    fields: Vec<SecretField>,
}

#[derive(Debug)]
pub(crate) struct SecretField {
    ask: SecretAsk,
    value: TextDocument,
    shown: bool,
}

impl SecretForm {
    pub(crate) fn new(id: u64, asks: Vec<SecretAsk>) -> Option<SecretForm> {
        if asks.is_empty() {
            return None;
        }
        Some(SecretForm {
            id,
            fields: asks
                .into_iter()
                .map(|ask| SecretField {
                    ask,
                    value: TextDocument::new(""),
                    shown: false,
                })
                .collect(),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn reveal(&mut self, at: usize) {
        if let Some(field) = self.fields.get_mut(at) {
            field.shown = !field.shown;
        }
    }

    pub(crate) fn fields(&self) -> &[SecretField] {
        &self.fields
    }

    pub(crate) fn is_filled(&self) -> bool {
        self.fields
            .iter()
            .any(|field| !field.value.text().trim().is_empty())
    }

    pub(crate) fn into_response(self) -> Response {
        Response::Secrets(
            self.fields
                .into_iter()
                .map(|field| {
                    let value = Secret::new(field.value.text().trim());
                    field.value.set_text("");
                    (field.ask.name().clone(), value)
                })
                .collect(),
        )
    }
}

impl SecretField {
    pub(crate) fn ask(&self) -> &SecretAsk {
        &self.ask
    }

    pub(crate) fn value(&self) -> &TextDocument {
        &self.value
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.shown
    }
}
