use std::path::{Path, PathBuf};

use rikka_theme::{EditorColor, Role, TerminalColor, ThemeSpec, Token, Variant};
use rikka_types::Color;

#[derive(Clone, Debug)]
pub struct Draft {
    spec: ThemeSpec,
    saved: Option<ThemeSpec>,
    file: Option<PathBuf>,
}

impl Draft {
    #[must_use]
    pub fn new(spec: ThemeSpec) -> Self {
        Self {
            spec,
            saved: None,
            file: None,
        }
    }

    #[must_use]
    pub fn open(spec: ThemeSpec, file: PathBuf) -> Self {
        Self {
            saved: Some(spec.clone()),
            spec,
            file: Some(file),
        }
    }

    #[must_use]
    pub fn spec(&self) -> &ThemeSpec {
        &self.spec
    }

    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    #[must_use]
    pub fn is_new(&self) -> bool {
        self.saved.is_none()
    }

    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.saved.as_ref() != Some(&self.spec)
    }

    #[must_use]
    pub fn is_named(&self) -> bool {
        !self.spec.name.trim().is_empty()
    }

    #[must_use]
    pub fn overrides(&self) -> usize {
        let roles = self
            .spec
            .colors
            .declared()
            .filter(|(role, _)| !role.is_required())
            .count();
        roles + self.spec.terminal.len() + self.spec.syntax.len() + self.spec.editor.len()
    }

    pub fn rename(&mut self, name: &str) {
        name.trim().clone_into(&mut self.spec.name);
    }

    pub fn turn(&mut self, variant: Variant) {
        self.spec = self.spec.clone().turned(variant);
    }

    pub fn set_base(&mut self, color: Color) {
        self.spec.colors.set(Role::Base, color);
        self.spec.variant = Variant::of_ground(color);
    }

    pub fn set(&mut self, role: Role, color: Color) {
        match role {
            Role::Base => self.set_base(color),
            _ => self.spec.colors.set(role, color),
        }
    }

    pub fn derive(&mut self, role: Role) {
        self.spec.colors.derive(role);
    }

    pub fn set_terminal(&mut self, color: TerminalColor, value: Color) {
        self.spec.terminal.set(color, value);
    }

    pub fn derive_terminal(&mut self, color: TerminalColor) {
        self.spec.terminal.clear(color);
    }

    pub fn set_syntax(&mut self, token: Token, value: Color) {
        self.spec.syntax.set(token, value);
    }

    pub fn derive_syntax(&mut self, token: Token) {
        self.spec.syntax.clear(token);
    }

    pub fn set_editor(&mut self, color: EditorColor, value: Color) {
        self.spec.editor.set(color, value);
    }

    pub fn derive_editor(&mut self, color: EditorColor) {
        self.spec.editor.clear(color);
    }

    pub fn derive_all(&mut self) {
        let declared: Vec<Role> = self.spec.colors.declared().map(|(role, _)| role).collect();
        for role in declared {
            self.spec.colors.derive(role);
        }
        self.spec.terminal = Default::default();
        self.spec.syntax = Default::default();
        self.spec.editor = Default::default();
    }

    pub fn saved_as(&mut self, saved: ThemeSpec, file: PathBuf) {
        self.spec.slug.clone_from(&saved.slug);
        self.saved = Some(saved);
        self.file = Some(file);
    }

    pub fn revert(&mut self) {
        if let Some(saved) = &self.saved {
            self.spec = saved.clone();
        }
    }
}
