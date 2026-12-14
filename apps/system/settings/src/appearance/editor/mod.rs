mod preview;
mod swatches;
mod view;

use rikka_app::prelude::*;
use rikka_theme::ThemeSpec;
use settings_themes::Draft;

use crate::appearance::component::Appearance;

pub(super) use view::view;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaving {
    Gallery,
    Window,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Simple,
    Detailed,
}

impl Mode {
    const ALL: [Mode; 2] = [Mode::Simple, Mode::Detailed];

    fn label(self) -> Label {
        match self {
            Mode::Simple => tr!("settings.appearance.editor.simple"),
            Mode::Detailed => tr!("settings.appearance.editor.detailed"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Editor {
    draft: Draft,
    name: TextDocument,
    mode: Mode,
    trying: bool,
    open: Vec<swatches::Group>,
    leaving: Option<Leaving>,
    saving: bool,
}

impl Editor {
    pub(super) fn new(draft: Draft) -> Self {
        let mode = match draft.overrides() {
            0 => Mode::Simple,
            _ => Mode::Detailed,
        };
        Self {
            name: TextDocument::new(&draft.spec().name),
            draft,
            mode,
            trying: false,
            open: vec![swatches::Group::Surfaces],
            leaving: None,
            saving: false,
        }
    }

    pub(super) fn draft(&self) -> &Draft {
        &self.draft
    }

    pub(super) fn is_trying(&self) -> bool {
        self.trying
    }

    pub(super) fn trying(&mut self, on: bool) {
        self.trying = on;
    }

    pub(super) fn is_saving(&self) -> bool {
        self.saving
    }

    pub(super) fn saving(&mut self, saving: bool) {
        self.saving = saving;
    }

    pub(super) fn leaving(&self) -> Option<Leaving> {
        self.leaving
    }

    pub(super) fn ask_leaving(&mut self, leaving: Leaving) {
        motion::reshape();
        self.leaving = Some(leaving);
    }

    pub(super) fn take_leaving(&mut self) -> Option<Leaving> {
        motion::reshape();
        self.leaving.take()
    }

    pub(super) fn ready_to_save(&mut self) -> Option<ThemeSpec> {
        self.draft.rename(&self.name.text());
        self.draft.is_named().then(|| self.draft.spec().clone())
    }

    pub(super) fn saved(&mut self, saved: ThemeSpec, file: std::path::PathBuf) {
        self.draft.saved_as(saved, file);
    }
}

fn change(appearance: &mut Appearance, commit: bool, edit: impl FnOnce(&mut Draft)) {
    if let Some(editor) = appearance.editor_mut() {
        edit(&mut editor.draft);
    }
    appearance.edited(commit);
}

fn rename(appearance: &mut Appearance) {
    if let Some(editor) = appearance.editor_mut() {
        let name = editor.name.text();
        editor.draft.rename(&name);
    }
    appearance.edited(true);
}

fn choose_mode(appearance: &mut Appearance, mode: Mode) {
    if let Some(editor) = appearance.editor_mut() {
        motion::reshape();
        editor.mode = mode;
    }
}

fn toggle_group(appearance: &mut Appearance, group: swatches::Group) {
    if let Some(editor) = appearance.editor_mut() {
        motion::reshape();
        match editor.open.iter().position(|open| *open == group) {
            Some(at) => {
                editor.open.remove(at);
            }
            None => editor.open.push(group),
        }
    }
}

fn revert(appearance: &mut Appearance) {
    change(appearance, true, |draft| draft.revert());
    if let Some(editor) = appearance.editor_mut() {
        editor.name = TextDocument::new(&editor.draft.spec().name);
    }
}
