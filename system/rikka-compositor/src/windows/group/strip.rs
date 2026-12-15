use std::sync::Arc;

use rikka_compositor_caption::{Caption, TabRow, TabSlot};
use rikka_compositor_desktop::{WindowId, WindowKind};
use rikka_compositor_shell::ToplevelId;

use super::super::Windows;
use super::carries_buttons;
use super::members::{Member, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTarget {
    Window,
    Client(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StripTab {
    pub(crate) member: WindowId,
    pub(crate) target: TabTarget,
    pub(crate) title: Arc<str>,
    pub(crate) icon: Option<u32>,
    pub(crate) closable: bool,
    pub(crate) app: Arc<str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StripTabs {
    pub(crate) tabs: Vec<StripTab>,
    pub(crate) selected: usize,
}

pub(crate) fn members_before(tabs: &[StripTab], slot: usize, skipped: Option<WindowId>) -> usize {
    let mut last = None;
    let mut members = 0;
    for tab in tabs.iter().take(slot) {
        if Some(tab.member) != skipped && last != Some(tab.member) {
            last = Some(tab.member);
            members += 1;
        }
    }
    members
}

impl StripTab {
    pub(crate) fn key(&self) -> (WindowId, Option<u32>) {
        match self.target {
            TabTarget::Window => (self.member, None),
            TabTarget::Client(id) => (self.member, Some(id)),
        }
    }
}

impl Windows {
    pub(crate) fn toplevel_of(&self, window: WindowId) -> Option<ToplevelId> {
        match self.desktop.window(window)?.kind() {
            WindowKind::Xdg(toplevel) => Some(toplevel),
            WindowKind::X11(_) | WindowKind::Group => None,
        }
    }

    pub(crate) fn member(&self, window: WindowId) -> Option<&Member> {
        self.members.get(self.toplevel_of(window)?)
    }

    fn offers_tabs(&self, window: WindowId) -> bool {
        self.member(window)
            .is_some_and(|client| !client.tabs.is_empty())
    }

    pub(crate) fn strip_tabs(&self, window: WindowId) -> Option<StripTabs> {
        let record = self.group_record(window)?;
        self.group_of(window)?;
        let stack = record.tree.tabs_of(window)?;
        let shown = record.tree.shown_tab_of(window).unwrap_or(window);
        let mut tabs = Vec::new();
        let mut selected = 0;
        for &member in stack {
            let names = record.names(member);
            let client = self.member(member).filter(|client| !client.tabs.is_empty());
            match client {
                Some(client) => {
                    let chosen = client.selected_index().unwrap_or(0);
                    for (index, tab) in client.tabs.iter().enumerate() {
                        if member == shown && index == chosen {
                            selected = tabs.len();
                        }
                        tabs.push(StripTab {
                            member,
                            target: TabTarget::Client(tab.id),
                            title: tab.title.clone(),
                            icon: tab.icon,
                            closable: tab.closable,
                            app: names.app.clone(),
                        });
                    }
                }
                None => {
                    if member == shown {
                        selected = tabs.len();
                    }
                    tabs.push(StripTab {
                        member,
                        target: TabTarget::Window,
                        title: names.title.clone(),
                        icon: None,
                        closable: true,
                        app: names.app.clone(),
                    });
                }
            }
        }
        Some(StripTabs { tabs, selected })
    }

    pub(crate) fn strip_anchor(&self, window: WindowId) -> Option<WindowId> {
        self.group_record(window)?
            .tree
            .tabs_of(window)?
            .first()
            .copied()
    }

    pub(crate) fn strip_caption(&self, window: WindowId) -> Option<Caption> {
        let group = self.group_of(window)?;
        let record = self.groups.get(group)?;
        if record.solo.is_some() {
            return None;
        }
        let outer = self.desktop.window(group)?.geometry();
        let pane = self.arrangement(group)?.pane_of(window)?.rect;
        let member = self.desktop.window(window)?;
        let visible = member.geometry().intersection(pane).unwrap_or(pane).size;
        let caption = match (
            member.frame().title > 0,
            member.well(),
            self.role_of(window),
        ) {
            (true, _, _) => Caption::new(visible),
            (
                false,
                Some(_),
                Some(Role::Pane {
                    carries_buttons: false,
                }),
            )
            | (false, None, _) => return None,
            (false, Some(well), _) => Caption::within(visible, well),
        };
        let caption = caption
            .with_buttons(carries_buttons(pane, outer))
            .with_maximized(self.enlargements(group).maximized);
        let stack = record.tree.tabs_of(window)?;
        let shown = record.tree.shown_tab_of(window).unwrap_or(window);
        if stack.len() == 1 && !self.offers_tabs(shown) {
            return Some(caption);
        }
        let StripTabs { tabs, .. } = self.strip_tabs(window)?;
        let slots = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| TabSlot {
                closable: tab.closable,
                starts_run: index == 0 || tabs[index - 1].app != tab.app,
            })
            .collect();
        Some(caption.with_tabs(TabRow {
            slots,
            opens: self.offers_tabs(shown),
        }))
    }

    pub(crate) fn member_title(&self, window: WindowId) -> Option<Arc<str>> {
        Some(self.group_record(window)?.names(window).title)
    }
}
