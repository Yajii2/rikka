use rikka_app::prelude::*;

use crate::social::Social;

#[derive(State)]
pub(crate) struct Naming {
    open: Tracked<bool>,
    #[untracked]
    field: TextDocument,
    named: Tracked<bool>,
}

impl Naming {
    pub(crate) fn new() -> Naming {
        Naming {
            open: Tracked::new(false),
            field: TextDocument::new(""),
            named: Tracked::new(false),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        *self.open
    }

    pub(crate) fn field(&self) -> &TextDocument {
        &self.field
    }

    pub(crate) fn is_named(&self) -> bool {
        *self.named
    }

    pub(crate) fn typed(&mut self) {
        let named = !self.field.text().trim().is_empty();
        self.named.set(named);
    }

    pub(crate) fn close(&mut self) {
        self.open.set(false);
    }
}

impl std::fmt::Debug for Naming {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Naming")
            .field("open", &*self.open)
            .finish_non_exhaustive()
    }
}

impl Social {
    pub(crate) fn ask_name(&mut self) {
        self.naming.field.clear();
        self.naming.named.set(false);
        self.naming.open.set(true);
    }

    pub(crate) fn name_workspace(&mut self) {
        let name = self.naming.field.text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        self.naming.close();
        let tree = self.tree();
        self.layouts.name(&name, tree);
        self.named_changed();
    }

    pub(crate) fn restore_workspace(&mut self, name: &str) {
        let Some(tree) = self
            .layouts
            .named()
            .iter()
            .find(|named| named.name == name)
            .map(|named| named.tree.clone())
        else {
            return;
        };
        motion::reshape();
        self.arrange(&tree);
        self.save_soon();
    }

    pub(crate) fn forget_workspace(&mut self, name: &str) {
        if self.layouts.forget(name) {
            self.named_changed();
        }
    }

    fn named_changed(&mut self) {
        self.named.set(
            self.layouts
                .named()
                .iter()
                .map(|named| named.name.clone())
                .collect(),
        );
        self.save_soon();
    }
}
