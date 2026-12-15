use rikka_compositor_desktop::WindowId;
use rikka_compositor_geometry::{Direction, Logical, Rect};
use rikka_compositor_group::{Place, Step};
use rikka_compositor_tiling::neighbour;

use super::membership::Departure;
use crate::context::{WindowsCtx, windows_ref};
use crate::windows::Windows;

impl Windows {
    fn neighbour_window(&self, from: WindowId, direction: Direction) -> Option<WindowId> {
        if let Some(group) = self.group_of(from)
            && let Some(arrangement) = self.arrangement(group)
            && let Some(pane) = arrangement.pane_of(from)
            && let Some(beside) = neighbour(
                pane.rect,
                direction,
                arrangement.panes.iter().map(|pane| (pane.shown, pane.rect)),
                |_| 0,
            )
        {
            return Some(beside);
        }
        let unit = self.unit_of(from);
        let origin = self.desktop.window(unit)?.geometry();
        let output = self.output_of(unit);
        self.desktop
            .stacking()
            .filter(|candidate| *candidate != unit)
            .filter(|candidate| self.output_of(*candidate) == output)
            .filter_map(|candidate| {
                let record = self.desktop.window(candidate)?;
                let shown = record.visibility().shown() && !record.unmanaged();
                let target = self.group_focus(candidate);
                let distance = beyond(origin, record.geometry(), direction)?;
                (shown && self.joinable(target)).then_some((target, distance))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(target, _)| target)
    }
}

fn beyond(from: Rect<i32, Logical>, to: Rect<i32, Logical>, direction: Direction) -> Option<f64> {
    let (from_centre, to_centre) = (from.to_f64().centre(), to.to_f64().centre());
    let (along, across) = match direction {
        Direction::Left => (from_centre.x - to_centre.x, to_centre.y - from_centre.y),
        Direction::Right => (to_centre.x - from_centre.x, to_centre.y - from_centre.y),
        Direction::Up => (from_centre.y - to_centre.y, to_centre.x - from_centre.x),
        Direction::Down => (to_centre.y - from_centre.y, to_centre.x - from_centre.x),
    };
    (along > 0.0).then(|| along + across.abs() * 2.0)
}

impl WindowsCtx<'_> {
    pub(crate) fn step_tab(&mut self, step: Step) {
        let Some(focused) = windows_ref!(self).focused_window() else {
            return;
        };
        let next = self
            .windows
            .group_record(focused)
            .and_then(|record| record.tree.step(step));
        if let Some(next) = next {
            self.focus_window(Some(next));
        }
    }

    pub(crate) fn join_toward(&mut self, direction: Direction) {
        let Some(focused) = windows_ref!(self).focused_window() else {
            return;
        };
        let Some(target) = self.windows.neighbour_window(focused, direction) else {
            return;
        };
        self.join(
            focused,
            Place::Tab {
                into: target,
                index: usize::MAX,
            },
        );
    }

    pub(crate) fn leave_focused_group(&mut self) {
        let Some(focused) = windows_ref!(self).focused_window() else {
            return;
        };
        if self.leave_group(focused, Departure::Released) {
            self.focus_window(Some(focused));
        }
    }
}
