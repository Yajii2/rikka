use rikka_compositor_caption::Caption;
use rikka_compositor_desktop::WindowId;
use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_compositor_shell::ToplevelId;

use super::arrange::Settle;
use super::members::{Role, Split};
use super::membership::Departure;
use super::strip::{StripTabs, TabTarget, members_before};
use crate::context::{WindowsCtx, input_ref};
use crate::windows::{Enlargement, gripped};

impl WindowsCtx<'_> {
    pub(crate) fn activate_member(&mut self, member: WindowId) -> bool {
        let Some(group) = self.windows.group_of(member) else {
            return false;
        };
        let Some(record) = self.windows.groups.get_mut(group) else {
            return false;
        };
        let stack = record.tree.tabs_of(member).map(<[WindowId]>::to_vec);
        let outgoing = record.tree.shown_tab_of(member);
        if !record.tree.activate(member) {
            return false;
        }
        if let (Some(stack), Some(outgoing)) = (stack, outgoing)
            && outgoing != member
        {
            let position = |window: WindowId| stack.iter().position(|tab| *tab == window);
            let forward = position(member) > position(outgoing);
            self.animations.turn_page(member, outgoing, forward);
        }
        self.arrange_group(group, Settle::Stand);
        true
    }

    pub(crate) fn turned(&mut self, outgoing: WindowId) {
        self.animations.settle_turn(outgoing);
        if let Some(group) = self.windows.group_of(outgoing) {
            self.arrange_group(group, Settle::Stand);
        }
    }

    pub(crate) fn activate_strip_tab(&mut self, owner: WindowId, index: usize) {
        let Some(StripTabs { tabs, .. }) = self.windows.strip_tabs(owner) else {
            return;
        };
        let Some(tab) = tabs.get(index) else {
            return;
        };
        if let TabTarget::Client(id) = tab.target
            && let Some(client) = self.windows.member(tab.member)
        {
            client.activate(id);
        }
        self.focus_window(Some(tab.member));
    }

    pub(crate) fn close_strip_tab(&mut self, owner: WindowId, index: usize) {
        let Some(StripTabs { tabs, .. }) = self.windows.strip_tabs(owner) else {
            return;
        };
        let Some(tab) = tabs.get(index) else {
            return;
        };
        match tab.target {
            TabTarget::Client(id) => match self.windows.member(tab.member) {
                Some(client) => client.close(id),
                None => self.close_window(tab.member),
            },
            TabTarget::Window => self.close_window(tab.member),
        }
    }

    pub(crate) fn new_strip_tab(&mut self, owner: WindowId) {
        let Some(record) = self.windows.group_record(owner) else {
            return;
        };
        let shown = record.tree.shown_tab_of(owner);
        if let Some(client) = shown.and_then(|shown| self.windows.member(shown)) {
            client.new_tab();
        }
    }

    pub(crate) fn move_strip_tab(&mut self, owner: WindowId, from: usize, slot: usize) -> usize {
        let Some(StripTabs { tabs, .. }) = self.windows.strip_tabs(owner) else {
            return from;
        };
        let Some(dragged) = tabs.get(from).cloned() else {
            return from;
        };
        let run: Vec<usize> = (0..tabs.len())
            .filter(|index| tabs[*index].member == dragged.member)
            .collect();
        let (first, last) = (run[0], run[run.len() - 1]);
        if let TabTarget::Client(id) = dragged.target
            && run.len() > 1
        {
            let within = slot.clamp(first, last + 1);
            let local = match within > from {
                true => within - first - 1,
                false => within - first,
            };
            let to = first + local;
            if to != from
                && let Some(client) = self.windows.member(dragged.member)
            {
                client.move_tab(id, local);
            }
            return to;
        }
        let Some(group) = self.windows.group_of(dragged.member) else {
            return from;
        };
        let index = members_before(&tabs, slot, Some(dragged.member));
        let moved = self
            .windows
            .groups
            .get_mut(group)
            .is_some_and(|record| record.tree.reorder(dragged.member, index));
        if moved {
            self.arrange_group(group, Settle::Stand);
        }
        self.windows
            .strip_tabs(owner)
            .and_then(|strip| strip.tabs.iter().position(|tab| *tab == dragged))
            .unwrap_or(from)
    }

    pub(crate) fn tear_strip_tab(
        &mut self,
        owner: WindowId,
        index: usize,
        at: Point<f64, Logical>,
    ) -> bool {
        let Some(StripTabs { tabs, .. }) = self.windows.strip_tabs(owner) else {
            return false;
        };
        let Some(tab) = tabs.get(index).cloned() else {
            return false;
        };
        let alone = tabs
            .iter()
            .filter(|other| other.member == tab.member)
            .count()
            == 1;
        let Some(group) = self.windows.group_of(tab.member) else {
            return false;
        };
        match (tab.target, alone) {
            (TabTarget::Window, _) | (TabTarget::Client(_), true) => {
                self.tear_member(tab.member, at);
                true
            }
            (TabTarget::Client(id), false) => {
                let size = self.detached_size(group, tab.member);
                let from = self
                    .windows
                    .desktop
                    .window(tab.member)
                    .map(|record| record.geometry())
                    .unwrap_or_else(|| Rect::new(at.to_i32_round(), size));
                let grip = (at.x - f64::from(from.loc.x)) / f64::from(from.size.w.max(1));
                let token = self.windows.members.mint_split(Split { size, grip });
                if let Some(client) = self.windows.member(tab.member) {
                    client.split(id, &token);
                }
                false
            }
        }
    }

    pub(crate) fn tear_member(&mut self, member: WindowId, at: Point<f64, Logical>) {
        let Some(group) = self.windows.group_of(member) else {
            return;
        };
        let size = self.detached_size(group, member);
        let from = self
            .windows
            .desktop
            .window(member)
            .map(|record| record.geometry())
            .unwrap_or_else(|| Rect::new(at.to_i32_round(), size));
        let rect = Rect::new(gripped(from, size, at), size);
        self.leave_group(member, Departure::Detached(rect));
        self.animations.resize(member, from.size, size);
        self.start_move(member, at);
    }

    fn detached_size(&self, group: WindowId, member: WindowId) -> Size<i32, Logical> {
        let restore = self
            .windows
            .groups
            .get(group)
            .and_then(|record| record.restore.get(&member).copied());
        restore.unwrap_or_else(|| self.standing_size(member))
    }

    pub(crate) fn arrive_split(&mut self, window: WindowId, token: &str) -> bool {
        let Some(split) = self.windows.members.take_split(token) else {
            return false;
        };
        let at = self.cursor.position();
        let size = split.size;
        let loc = Point::new(
            (at.x - split.grip * f64::from(size.w)).round() as i32,
            (at.y - f64::from(Caption::BAR) / 2.0).round() as i32,
        );
        self.stand(window, Rect::new(loc, size));
        if input_ref!(self).pointer_pressed() {
            self.start_move(window, at);
        }
        true
    }

    pub(crate) fn member_joined(&mut self, toplevel: ToplevelId) {
        let group = self
            .windows
            .desktop
            .window_for_toplevel(toplevel)
            .and_then(|window| self.windows.group_of(window));
        match group {
            Some(group) => self.arrange_group(group, Settle::Stand),
            None => {
                if let Some(member) = self.windows.members.get_mut(toplevel) {
                    member.tell(Role::Standalone);
                }
            }
        }
    }

    pub(crate) fn member_committed(&mut self, toplevel: ToplevelId) {
        let group = self
            .windows
            .desktop
            .window_for_toplevel(toplevel)
            .and_then(|window| self.windows.group_of(window));
        if let Some(group) = group {
            self.arrange_group(group, Settle::Stand);
        }
    }

    pub(crate) fn toggle_solo(&mut self, member: WindowId, on: bool) {
        let Some(group) = self.windows.group_of(member) else {
            return;
        };
        let Some(record) = self.windows.groups.get_mut(group) else {
            return;
        };
        let wanted = on.then_some(member);
        if record.solo == wanted {
            return;
        }
        record.solo = wanted;
        if on {
            record.tree.activate(member);
            self.enlarge(group, Enlargement::Fullscreen, None);
        } else {
            self.shrink(group, Enlargement::Fullscreen);
        }
        self.arrange_group(group, Settle::Stand);
    }
}
