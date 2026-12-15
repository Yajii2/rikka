use rikka_compositor_desktop::{WindowId, WindowKind};
use rikka_compositor_geometry::{Logical, Point, Rect};
use rikka_compositor_shell::ToplevelStates;

use super::Settle;
use crate::context::WindowsCtx;

impl WindowsCtx<'_> {
    pub(crate) fn stand(&mut self, window: WindowId, rect: Rect<i32, Logical>) -> bool {
        self.frames.request_all();
        let tiled = self.windows.is_tiled(window);
        let Some((record, policy)) = self.windows.desktop.window_and_policy_mut(window) else {
            return false;
        };
        record.set_placement(policy.placement(tiled));
        self.refresh_frame(window);
        let Some((record, policy)) = self.windows.desktop.window_and_policy_mut(window) else {
            return false;
        };
        match record.kind() {
            WindowKind::Xdg(_) => {
                let mut geometry = record.geometry();
                geometry.loc = rect.loc;
                record.set_geometry(geometry);
                let states = policy.states(tiled);
                let configure = &mut policy.configure;
                configure.size = Some(rect.size);
                configure.states = (configure.states & ToplevelStates::ACTIVATED) | states;
                self.windows.queue_configure(window);
                true
            }
            WindowKind::X11(_) => self.configure_x11(window, rect),
            WindowKind::Group => {
                record.set_geometry(rect);
                self.arrange_group(window, Settle::Stand);
                true
            }
        }
    }

    pub(crate) fn move_window(&mut self, window: WindowId, to: Point<i32, Logical>) {
        self.frames.request_all();
        let Some(record) = self.windows.desktop.window(window) else {
            return;
        };
        let rect = Rect::new(to, record.geometry().size);
        let delta = to - record.geometry().loc;
        match record.kind() {
            WindowKind::Xdg(_) => {
                if let Some(record) = self.windows.desktop.window_mut(window) {
                    record.set_geometry(rect);
                }
            }
            WindowKind::X11(_) => {
                self.configure_x11(window, rect);
            }
            WindowKind::Group => {
                if let Some(record) = self.windows.desktop.window_mut(window) {
                    record.set_geometry(rect);
                }
                for member in self.windows.desktop.members(window).to_vec() {
                    let at = self
                        .windows
                        .desktop
                        .window(member)
                        .map(|record| record.geometry().loc + delta);
                    if let Some(at) = at {
                        self.move_window(member, at);
                    }
                }
            }
        }
    }

    pub(crate) fn close_window(&mut self, window: WindowId) {
        let Some(kind) = self
            .windows
            .desktop
            .window(window)
            .map(|window| window.kind())
        else {
            return;
        };
        match kind {
            WindowKind::Xdg(toplevel) => self.shell.close_toplevel(toplevel),
            WindowKind::X11(x11) => self.x11.close(x11),
            WindowKind::Group => {
                for member in self.windows.desktop.members(window).to_vec() {
                    self.close_window(member);
                }
            }
        }
    }
}
