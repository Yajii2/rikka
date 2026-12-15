mod aim;
mod arrange;
mod commands;
mod members;
mod membership;
mod strip;
mod tabs;

use std::collections::HashMap;
use std::sync::Arc;

use rikka_compositor_desktop::WindowId;
use rikka_compositor_geometry::{Logical, Rect, Size};
use rikka_compositor_group::{Arrangement, DividerId, Group, Pane};
use slotmap::SecondaryMap;

pub(crate) use aim::{Joining, stage_joining};
pub(crate) use arrange::Settle;
pub(crate) use members::{ClientTab, Member, Members, Role};
pub(crate) use membership::Departure;
pub(crate) use strip::{StripTab, StripTabs};

use super::Windows;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Names {
    pub(crate) title: Arc<str>,
    pub(crate) app: Arc<str>,
}

#[derive(Debug)]
pub(crate) struct GroupRecord {
    pub(crate) tree: Group<WindowId>,
    pub(crate) solo: Option<WindowId>,
    minima: HashMap<WindowId, Size<i32, Logical>>,
    restore: HashMap<WindowId, Size<i32, Logical>>,
    names: HashMap<WindowId, Names>,
}

impl GroupRecord {
    fn new(tree: Group<WindowId>) -> Self {
        Self {
            tree,
            solo: None,
            minima: HashMap::new(),
            restore: HashMap::new(),
            names: HashMap::new(),
        }
    }

    pub(crate) fn names(&self, member: WindowId) -> Names {
        self.names.get(&member).cloned().unwrap_or_default()
    }

    pub(crate) fn arrangement(&self, outer: Rect<i32, Logical>) -> Arrangement<WindowId> {
        if let Some(solo) = self.solo {
            return Arrangement {
                panes: vec![Pane {
                    rect: outer,
                    members: vec![solo],
                    shown: solo,
                }],
                dividers: Vec::new(),
            };
        }
        self.tree
            .arrange(outer, |member| minimum_in(&self.minima, member))
    }

    pub(crate) fn drag(&mut self, outer: Rect<i32, Logical>, divider: &DividerId, to: f64) -> bool {
        let minima = &self.minima;
        self.tree
            .drag(outer, divider, to, |member| minimum_in(minima, member))
    }

    pub(crate) fn minimum(&self) -> Size<i32, Logical> {
        self.tree.minimum(|member| minimum_in(&self.minima, member))
    }
}

fn minimum_in(
    minima: &HashMap<WindowId, Size<i32, Logical>>,
    member: WindowId,
) -> Size<i32, Logical> {
    minima.get(&member).copied().unwrap_or_else(Size::zero)
}

pub(crate) fn carries_buttons(pane: Rect<i32, Logical>, outer: Rect<i32, Logical>) -> bool {
    pane.loc.y == outer.loc.y && pane.loc.x + pane.size.w == outer.loc.x + outer.size.w
}

#[derive(Debug, Default)]
pub(crate) struct Groups {
    records: SecondaryMap<WindowId, GroupRecord>,
}

impl Groups {
    pub(crate) fn get(&self, group: WindowId) -> Option<&GroupRecord> {
        self.records.get(group)
    }

    pub(crate) fn get_mut(&mut self, group: WindowId) -> Option<&mut GroupRecord> {
        self.records.get_mut(group)
    }

    fn insert(&mut self, group: WindowId, record: GroupRecord) {
        self.records.insert(group, record);
    }

    fn remove(&mut self, group: WindowId) -> Option<GroupRecord> {
        self.records.remove(group)
    }
}

impl Windows {
    pub(crate) fn group_of(&self, window: WindowId) -> Option<WindowId> {
        self.desktop.window(window)?.host()
    }

    pub(crate) fn unit_of(&self, window: WindowId) -> WindowId {
        self.desktop.unit_of(window)
    }

    pub(crate) fn is_group(&self, window: WindowId) -> bool {
        self.desktop
            .window(window)
            .is_some_and(|record| record.is_group())
    }

    pub(crate) fn group_record(&self, window: WindowId) -> Option<&GroupRecord> {
        let group = match self.is_group(window) {
            true => window,
            false => self.group_of(window)?,
        };
        self.groups.get(group)
    }

    pub(crate) fn group_focus(&self, window: WindowId) -> WindowId {
        match self.is_group(window) {
            true => self
                .groups
                .get(window)
                .map_or(window, |record| record.tree.focus()),
            false => window,
        }
    }

    pub(crate) fn arrangement(&self, group: WindowId) -> Option<Arrangement<WindowId>> {
        let geometry = self.desktop.window(group)?.geometry();
        Some(self.groups.get(group)?.arrangement(geometry))
    }

    pub(crate) fn grouped_together(&self, one: WindowId, other: WindowId) -> bool {
        let group = self.group_of(one);
        group.is_some() && group == self.group_of(other)
    }

    pub(crate) fn tell_role(&mut self, member: WindowId, role: Role) {
        if let Some(toplevel) = self.toplevel_of(member)
            && let Some(client) = self.members.get_mut(toplevel)
        {
            client.tell(role);
        }
    }

    pub(crate) fn role_of(&self, member: WindowId) -> Option<Role> {
        self.member(member)?.role()
    }

    pub(crate) fn real_windows(&self, unit: WindowId) -> Vec<WindowId> {
        match self.is_group(unit) {
            true => self.desktop.members(unit).to_vec(),
            false => vec![unit],
        }
    }
}
