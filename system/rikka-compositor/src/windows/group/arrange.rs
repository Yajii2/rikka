use std::collections::HashMap;

use rikka_compositor_desktop::{Placement, WindowId};
use rikka_compositor_geometry::{Logical, Rect, Size};
use rikka_compositor_group::DividerId;
use rikka_compositor_shell::ToplevelStates;

use super::{Role, carries_buttons};
use crate::context::WindowsCtx;
use crate::windows::record::Pane;

const TILED: ToplevelStates = ToplevelStates::TILED_LEFT
    .union(ToplevelStates::TILED_RIGHT)
    .union(ToplevelStates::TILED_TOP)
    .union(ToplevelStates::TILED_BOTTOM);

#[derive(Clone, Copy, Debug)]
struct Placed {
    member: WindowId,
    rect: Rect<i32, Logical>,
    shown: bool,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Settle {
    Stand,
    Travel,
    Glide(f64),
    Stretch,
}

impl WindowsCtx<'_> {
    pub(crate) fn arrange_group(&mut self, group: WindowId, settle: Settle) {
        let members = self.windows.desktop.members(group).to_vec();
        if members.is_empty() {
            return;
        }
        for member in &members {
            self.refresh_frame(*member);
        }
        let least = self.group_limits(group);
        let tiled = self.windows.is_tiled(group);
        let Some((record, policy)) = self.windows.desktop.window_and_policy_mut(group) else {
            return;
        };
        let placement = policy.placement(tiled);
        record.set_placement(placement);
        let mut outer = record.geometry();
        if placement == Placement::Floating {
            let fitted = Size::new(outer.size.w.max(least.w), outer.size.h.max(least.h));
            if fitted != outer.size {
                outer.size = fitted;
                record.set_geometry(outer);
            }
        }
        let Some(group_record) = self.windows.groups.get(group) else {
            return;
        };
        let solo = group_record.solo;
        let order = group_record.tree.members();
        let arrangement = group_record.arrangement(outer);
        let mut placed: Vec<Placed> = Vec::new();
        for pane in &arrangement.panes {
            let role = match (solo, pane.members.len()) {
                (Some(_), _) => Role::Pane {
                    carries_buttons: false,
                },
                (None, 1) => Role::Pane {
                    carries_buttons: carries_buttons(pane.rect, outer),
                },
                (None, _) => Role::Tab,
            };
            for member in &pane.members {
                placed.push(Placed {
                    member: *member,
                    rect: pane.rect,
                    shown: *member == pane.shown || self.animations.turning_out(*member),
                    role,
                });
            }
        }
        for member in &members {
            if !placed.iter().any(|placed| placed.member == *member) {
                placed.push(Placed {
                    member: *member,
                    rect: outer,
                    shown: false,
                    role: Role::Pane {
                        carries_buttons: false,
                    },
                });
            }
        }
        for placed in placed {
            self.windows.tell_role(placed.member, placed.role);
            let solo = solo == Some(placed.member);
            self.place_member(
                placed.member,
                placed.rect,
                placed.shown,
                solo,
                placement,
                settle,
            );
        }
        let mut drawn = order;
        drawn.sort_by_key(|member| !self.animations.turning_out(*member));
        if let Err(error) = self.windows.desktop.order_members(group, &drawn) {
            tracing::debug!("cannot order group members: {error}");
        }
        self.refresh_frame(group);
        self.redraw_window(group);
        self.windows.session_changed();
    }

    fn place_member(
        &mut self,
        member: WindowId,
        rect: Rect<i32, Logical>,
        shown: bool,
        solo: bool,
        placement: Placement,
        settle: Settle,
    ) {
        if let Err(error) = self.windows.desktop.set_tucked(member, !shown) {
            tracing::debug!("cannot tuck group member: {error}");
        }
        let mut states = TILED;
        states.set(ToplevelStates::SUSPENDED, !shown);
        let placement = match solo {
            true => {
                states.insert(ToplevelStates::FULLSCREEN);
                Placement::Fullscreen
            }
            false => placement,
        };
        if let Some(policy) = self.windows.desktop.policy_mut(member) {
            policy.pane = Some(Pane { placement, states });
        }
        self.refresh_frame(member);
        match settle {
            Settle::Stand => {
                self.stand(member, rect);
            }
            Settle::Travel => {
                self.travel(member, rect);
            }
            Settle::Glide(speed) => {
                self.travel_at(member, rect, Some(speed));
            }
            Settle::Stretch => {
                if self.stand(member, rect) {
                    self.stretch_to(member, rect, None);
                }
            }
        }
        let well = match shown && !solo {
            true => self.windows.member(member).and_then(|client| client.well),
            false => None,
        };
        if let Some(record) = self.windows.desktop.window_mut(member) {
            record.set_well(well);
        }
    }

    pub(crate) fn drag_pane_divider(&mut self, group: WindowId, divider: &DividerId, to: f64) {
        let Some(outer) = self
            .windows
            .desktop
            .window(group)
            .map(|record| record.geometry())
        else {
            return;
        };
        let moved = self
            .windows
            .groups
            .get_mut(group)
            .is_some_and(|record| record.drag(outer, divider, to));
        if moved {
            self.arrange_group(group, Settle::Stretch);
        }
    }

    pub(crate) fn group_limits(&mut self, group: WindowId) -> Size<i32, Logical> {
        let members = self.windows.desktop.members(group).to_vec();
        let minima: HashMap<WindowId, Size<i32, Logical>> = members
            .iter()
            .map(|member| (*member, self.size_limits(*member).0))
            .collect();
        let Some(record) = self.windows.groups.get_mut(group) else {
            return Size::new(0, 0);
        };
        record.minima = minima;
        record.minimum()
    }
}
