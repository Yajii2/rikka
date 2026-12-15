use std::sync::Arc;

use rikka_compositor_geometry::{Logical, Rect, Size};
use rikka_compositor_protocols::rikka_window_member_v1::{RikkaWindowMemberV1, State};
use rikka_compositor_shell::ToplevelId;
use slotmap::SecondaryMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClientTab {
    pub(crate) id: u32,
    pub(crate) title: Arc<str>,
    pub(crate) icon: Option<u32>,
    pub(crate) closable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Standalone,
    Tab,
    Pane { carries_buttons: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    DuplicateTab,
    UnknownTab,
}

#[derive(Debug, Default)]
struct Pending {
    well: Option<Option<Rect<i32, Logical>>>,
    tabs: Vec<ClientTab>,
    selected: Option<u32>,
}

#[derive(Debug)]
pub(crate) struct Member {
    object: RikkaWindowMemberV1,
    pub(crate) well: Option<Rect<i32, Logical>>,
    pub(crate) tabs: Vec<ClientTab>,
    pub(crate) selected: Option<u32>,
    pub(crate) claim: Option<String>,
    role: Option<Role>,
    pending: Pending,
}

impl Member {
    pub(crate) fn new(object: RikkaWindowMemberV1) -> Self {
        Self {
            object,
            well: None,
            tabs: Vec::new(),
            selected: None,
            claim: None,
            role: None,
            pending: Pending::default(),
        }
    }

    pub(crate) fn pend_well(&mut self, well: Option<Rect<i32, Logical>>) {
        self.pending.well = Some(well);
    }

    pub(crate) fn pend_tab(&mut self, tab: ClientTab) -> Result<(), Refused> {
        if self.pending.tabs.iter().any(|pending| pending.id == tab.id) {
            return Err(Refused::DuplicateTab);
        }
        self.pending.tabs.push(tab);
        Ok(())
    }

    pub(crate) fn pend_selection(&mut self, id: u32) {
        self.pending.selected = Some(id);
    }

    pub(crate) fn commit(&mut self) -> Result<(), Refused> {
        let pending = std::mem::take(&mut self.pending);
        let selected = pending.selected.or(self.selected);
        let known = |id: u32| pending.tabs.iter().any(|tab| tab.id == id);
        if let Some(id) = pending.selected
            && !pending.tabs.is_empty()
            && !known(id)
        {
            return Err(Refused::UnknownTab);
        }
        if let Some(well) = pending.well {
            self.well = well;
        }
        self.selected = selected.filter(|id| known(*id));
        self.tabs = pending.tabs;
        Ok(())
    }

    pub(crate) fn is(&self, object: &RikkaWindowMemberV1) -> bool {
        self.object == *object
    }

    pub(crate) fn selected_index(&self) -> Option<usize> {
        let selected = self.selected?;
        self.tabs.iter().position(|tab| tab.id == selected)
    }

    pub(crate) fn role(&self) -> Option<Role> {
        self.role
    }

    pub(crate) fn tell(&mut self, role: Role) {
        if self.role == Some(role) {
            return;
        }
        self.role = Some(role);
        self.object.state(match role {
            Role::Standalone => State::Standalone,
            Role::Tab => State::Tab,
            Role::Pane {
                carries_buttons: false,
            } => State::Pane,
            Role::Pane {
                carries_buttons: true,
            } => State::PaneWithButtons,
        });
    }

    pub(crate) fn activate(&self, id: u32) {
        self.object.activate(id);
    }

    pub(crate) fn close(&self, id: u32) {
        self.object.close(id);
    }

    pub(crate) fn move_tab(&self, id: u32, index: usize) {
        self.object
            .r#move(id, u32::try_from(index).unwrap_or(u32::MAX));
    }

    pub(crate) fn split(&self, id: u32, token: &str) {
        self.object.split(id, token);
    }

    pub(crate) fn new_tab(&self) {
        self.object.new_tab();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Split {
    pub(crate) size: Size<i32, Logical>,
    pub(crate) grip: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Members {
    members: SecondaryMap<ToplevelId, Member>,
    split: Option<PendingSplit>,
    minted: u64,
}

#[derive(Debug)]
struct PendingSplit {
    token: String,
    split: Split,
}

impl Members {
    pub(crate) fn get(&self, toplevel: ToplevelId) -> Option<&Member> {
        self.members.get(toplevel)
    }

    pub(crate) fn get_mut(&mut self, toplevel: ToplevelId) -> Option<&mut Member> {
        self.members.get_mut(toplevel)
    }

    pub(crate) fn contains(&self, toplevel: ToplevelId) -> bool {
        self.members.contains_key(toplevel)
    }

    pub(crate) fn insert(&mut self, toplevel: ToplevelId, member: Member) {
        self.members.insert(toplevel, member);
    }

    pub(crate) fn remove(&mut self, toplevel: ToplevelId, object: &RikkaWindowMemberV1) {
        if self
            .members
            .get(toplevel)
            .is_some_and(|member| member.is(object))
        {
            self.members.remove(toplevel);
        }
    }

    pub(crate) fn mint_split(&mut self, split: Split) -> String {
        self.minted += 1;
        let token = format!("split-{}", self.minted);
        self.split = Some(PendingSplit {
            token: token.clone(),
            split,
        });
        token
    }

    pub(crate) fn take_split(&mut self, token: &str) -> Option<Split> {
        let pending = self.split.take_if(|pending| pending.token == token)?;
        Some(pending.split)
    }
}
