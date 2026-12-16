use crate::language::Output;

pub(crate) struct License {
    pub(crate) spdx: &'static str,
    pub(crate) name: &'static str,
    pub(crate) url: &'static str,
    text: &'static str,
}

pub(crate) const BINDINGS: License = License {
    spdx: "MIT",
    name: "MIT License",
    url: "https://opensource.org/license/mit",
    text: include_str!("../../LICENSE"),
};

impl License {
    pub(crate) fn file(&self, path: impl Into<String>) -> Output {
        Output {
            path: path.into(),
            contents: self.text.to_owned(),
        }
    }
}
