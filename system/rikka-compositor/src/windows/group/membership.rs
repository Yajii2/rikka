use rikka_compositor_desktop::{NewWindow, Stack, WindowId};
use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_compositor_group::{Group, Place, Remains};

use super::GroupRecord;
use super::arrange::Settle;
use super::members::Role;
use crate::context::WindowsCtx;
use crate::windows::mode::Mode;
use crate::windows::tiling::Landing;
use crate::windows::{Enlargements, fallback_area};

const RELEASE_OFFSET: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Departure {
    Closed,
    Detached(Rect<i32, Logical>),
    Released,
}

impl WindowsCtx<'_> {
    pub(crate) fn join(&mut self, guest: WindowId, place: Place<WindowId>) -> bool {
        if self.windows.is_group(guest) {
            return self.merge(guest, place);
        }
        let host = place.target();
        if host == guest {
            return false;
        }
        if let Some(group) = self.windows.group_of(guest) {
            if self.windows.group_of(host) == Some(group) {
                return self.relocate(group, guest, place);
            }
            self.leave_group(guest, Departure::Released);
        }
        if !self.windows.joinable(guest) || !self.windows.joinable(host) {
            return false;
        }
        let restore = self.standing_size(guest);
        let covered = match place {
            Place::Tab { into, .. } => Some(self.shown_tab_of(into)),
            Place::Beside { .. } => None,
        };
        let group = match self.windows.group_of(host) {
            Some(group) => {
                let joined = self
                    .windows
                    .groups
                    .get_mut(group)
                    .map(|record| record.tree.join(guest, place));
                match joined {
                    Some(Ok(())) => group,
                    Some(Err(error)) => {
                        tracing::debug!("cannot join window group: {error}");
                        return false;
                    }
                    None => return false,
                }
            }
            None => match Group::new(host, guest, place) {
                Ok(tree) => match self.form_group(host, tree) {
                    Some(group) => group,
                    None => return false,
                },
                Err(error) => {
                    tracing::debug!("cannot form window group: {error}");
                    return false;
                }
            },
        };
        self.adopt(group, guest, restore);
        if let Some(covered) = covered {
            self.animations.cover(guest, covered);
        }
        self.arrange_group(group, Settle::Travel);
        self.focus_window(Some(guest));
        self.desktop_changed();
        true
    }

    fn shown_tab_of(&self, window: WindowId) -> WindowId {
        self.windows
            .group_record(window)
            .and_then(|record| record.tree.shown_tab_of(window))
            .unwrap_or(window)
    }

    fn relocate(&mut self, group: WindowId, member: WindowId, place: Place<WindowId>) -> bool {
        let moved = self
            .windows
            .groups
            .get_mut(group)
            .map(|record| record.tree.relocate(member, place));
        match moved {
            Some(Ok(())) => {
                self.arrange_group(group, Settle::Travel);
                self.focus_window(Some(member));
                self.desktop_changed();
                true
            }
            Some(Err(error)) => {
                tracing::debug!("cannot move window within its group: {error}");
                false
            }
            None => false,
        }
    }

    fn merge(&mut self, guests: WindowId, place: Place<WindowId>) -> bool {
        let members = self
            .windows
            .groups
            .get(guests)
            .map(|record| record.tree.members())
            .unwrap_or_default();
        if members.contains(&place.target()) {
            return false;
        }
        self.disband(guests);
        let mut joined = false;
        for (offset, member) in members.into_iter().enumerate() {
            let place = match place {
                Place::Tab { into, index } => Place::Tab {
                    into,
                    index: index.saturating_add(offset),
                },
                beside @ Place::Beside { .. } => beside,
            };
            joined |= self.join(member, place);
        }
        joined
    }

    pub(super) fn standing_size(&self, window: WindowId) -> Size<i32, Logical> {
        let geometry = self
            .windows
            .desktop
            .window(window)
            .map_or_else(|| fallback_area().size, |record| record.geometry().size);
        match self.windows.mode_of(window) {
            Mode::Free {
                restore: Some(restore),
            } => restore.size,
            Mode::Snapped(snapped) => snapped.restore.size,
            Mode::Enlarged(enlarged) => enlarged.restore.size,
            Mode::Free { restore: None } => geometry,
        }
    }

    fn form_group(&mut self, host: WindowId, tree: Group<WindowId>) -> Option<WindowId> {
        let record = self.windows.desktop.window(host)?;
        let (geometry, workspace) = (record.geometry(), record.workspace());
        let mut new = NewWindow::group(geometry);
        if let Some(workspace) = workspace {
            new = new.with_workspace(workspace);
        }
        let group = match self.windows.desktop.add_window(new) {
            Ok(group) => group,
            Err(error) => {
                tracing::warn!("cannot create window group: {error}");
                return None;
            }
        };
        if let Err(error) = self.windows.desktop.restack(group, Stack::Below(host)) {
            tracing::debug!("cannot stack window group: {error}");
        }
        let restore = self.standing_size(host);
        let mode = self.windows.mode_of(host);
        let floated = self
            .windows
            .desktop
            .policy(host)
            .is_some_and(|policy| policy.floated);
        self.windows.set_mode(group, mode);
        if let Some(policy) = self.windows.desktop.policy_mut(group) {
            policy.floated = floated;
        }
        self.windows.set_mode(host, Mode::default());
        self.sync_x11_maximized(host, Enlargements::default());
        if self.windows.tiling.replace(host, group) {
            let scrolls = self.windows.scrolls(group);
            self.windows.confine(group, scrolls);
        }
        self.windows.confine(host, false);
        self.windows.groups.insert(group, GroupRecord::new(tree));
        self.adopt(group, host, restore);
        Some(group)
    }

    fn adopt(&mut self, group: WindowId, guest: WindowId, restore: Size<i32, Logical>) {
        self.animations.finish_motion(guest);
        if self.windows.is_tiled(guest) {
            self.forget_tile(guest);
        }
        self.windows.forget_snap(guest);
        self.forget_offered_snap(guest);
        self.windows.set_mode(guest, Mode::default());
        self.sync_x11_maximized(guest, Enlargements::default());
        if let Err(error) = self.windows.desktop.embed(guest, group) {
            tracing::warn!("cannot embed window in its group: {error}");
            return;
        }
        let names = self.window_names(guest);
        if let Some(record) = self.windows.groups.get_mut(group) {
            record.restore.insert(guest, restore);
            record.names.insert(guest, names);
        }
    }

    pub(crate) fn rename_member(&mut self, window: WindowId) {
        let Some(group) = self.windows.group_of(window) else {
            return;
        };
        let names = self.window_names(window);
        let changed = self
            .windows
            .groups
            .get_mut(group)
            .is_some_and(|record| record.names.insert(window, names.clone()) != Some(names));
        if changed {
            self.redraw_window(group);
            self.windows.session_changed();
        }
    }

    pub(crate) fn leave_group(&mut self, member: WindowId, departure: Departure) -> bool {
        let Some(group) = self.windows.group_of(member) else {
            return false;
        };
        let Some(record) = self.windows.groups.remove(group) else {
            return false;
        };
        self.animations.forget_turns(member);
        let GroupRecord {
            tree,
            solo,
            minima,
            mut restore,
            mut names,
        } = record;
        let size = restore.remove(&member);
        names.remove(&member);
        let outer = self
            .windows
            .desktop
            .window(group)
            .map(|record| record.geometry());
        match tree.without(member) {
            Remains::Group(tree) => {
                self.windows.groups.insert(
                    group,
                    GroupRecord {
                        tree,
                        solo: solo.filter(|solo| *solo != member),
                        minima,
                        restore,
                        names,
                    },
                );
                self.release_member(member);
                self.place_departed(member, departure, outer, size);
                self.arrange_group(group, Settle::Travel);
            }
            Remains::Alone(last) => {
                self.release_member(member);
                self.place_departed(member, departure, outer, size);
                self.dissolve(group, last);
            }
        }
        self.desktop_changed();
        true
    }

    fn release_member(&mut self, member: WindowId) {
        self.animations.finish_motion(member);
        if let Err(error) = self.windows.desktop.release(member) {
            tracing::warn!("cannot release window from its group: {error}");
        }
        if let Some(policy) = self.windows.desktop.policy_mut(member) {
            policy.pane = None;
        }
        self.windows.captions.forget(member);
        self.refresh_frame(member);
        self.windows.tell_role(member, Role::Standalone);
    }

    fn place_departed(
        &mut self,
        member: WindowId,
        departure: Departure,
        outer: Option<Rect<i32, Logical>>,
        size: Option<Size<i32, Logical>>,
    ) {
        match departure {
            Departure::Closed => {}
            Departure::Detached(rect) => {
                self.stand(member, rect);
            }
            Departure::Released => {
                if self.windows.tiling_mode() {
                    let workspace = self
                        .windows
                        .desktop
                        .window(member)
                        .and_then(|record| record.workspace());
                    if let Some(workspace) = workspace {
                        self.windows
                            .place_tile(workspace, member, Landing::Beside(None));
                        self.retile(workspace.output());
                    }
                    return;
                }
                let Some(outer) = outer else {
                    return;
                };
                let size = size.unwrap_or(outer.size);
                let output = self.windows.output_of(member);
                let area = output.map_or(outer, |output| self.windows.usable_area(output));
                let at = Point::new(
                    (outer.loc.x + RELEASE_OFFSET)
                        .min(area.loc.x + area.size.w - size.w)
                        .max(area.loc.x),
                    (outer.loc.y + RELEASE_OFFSET)
                        .min(area.loc.y + area.size.h - size.h)
                        .max(area.loc.y),
                );
                self.travel(member, Rect::new(at, size));
            }
        }
    }

    fn dissolve(&mut self, group: WindowId, last: WindowId) {
        let Some(geometry) = self
            .windows
            .desktop
            .window(group)
            .map(|record| record.geometry())
        else {
            return;
        };
        let mode = self.windows.mode_of(group);
        let floated = self
            .windows
            .desktop
            .policy(group)
            .is_some_and(|policy| policy.floated);
        self.release_member(last);
        self.windows.set_mode(last, mode);
        if let Some(policy) = self.windows.desktop.policy_mut(last) {
            policy.floated = floated;
        }
        if self.windows.tiling.replace(group, last) {
            let scrolls = self.windows.scrolls(last);
            self.windows.confine(last, scrolls);
        }
        self.forget_group(group);
        self.sync_x11_maximized(last, mode.enlargements());
        self.travel(last, geometry);
    }

    fn disband(&mut self, group: WindowId) {
        for member in self.windows.desktop.members(group).to_vec() {
            self.release_member(member);
        }
        if let Some(workspace) = self.windows.tiling.remove(group)
            && self.windows.showing(workspace.output()) == Some(workspace)
        {
            self.forget_group(group);
            self.retile(workspace.output());
            return;
        }
        self.forget_group(group);
    }

    fn forget_group(&mut self, group: WindowId) {
        self.windows.groups.remove(group);
        self.animations.forget(group);
        self.windows.captions.forget(group);
        self.windows.desktop.remove_window(group);
        if self
            .windows
            .joining
            .as_ref()
            .is_some_and(|joining| joining.dragged() == group)
        {
            self.windows.joining = None;
        }
    }
}
