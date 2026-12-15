use std::time::Duration;

use rikka_compositor_caption::Part;
use rikka_compositor_desktop::{Hit, WindowId};
use rikka_compositor_geometry::{Logical, Point};
use rikka_compositor_group::Axis;
use rikka_compositor_seat::{
    Button as Pressed, CursorShape, GrabFocus, Motion, PointerGrab, PointerHandle,
};
use rikka_compositor_tiling::Edges;
use rikka_compositor_types::Press;
use rikka_input::evdev::{BTN_LEFT, BTN_MIDDLE};

use super::grabs::release;
use crate::context::{
    InputCtx, InputRef, WindowsCtx, input_ref, parts, person, windows_ctx, windows_ref,
};
use crate::state::Compositor;
use crate::windows::{Lit, around};

const DRAG_SLOP: f64 = 4.0;

impl InputRef<'_> {
    pub(crate) fn hit_under(&self, at: Point<f64, Logical>) -> Option<Hit> {
        self.windows
            .desktop
            .hit_under(&self.hit_surfaces(), at, |output| {
                around(self.windows, self.surfaces, output)
            })
    }

    pub(crate) fn caption_at(&self, at: Point<f64, Logical>) -> Option<(WindowId, Part)> {
        let Hit::Frame { window, local } = self.hit_under(at)? else {
            return None;
        };
        if windows_ref!(self).modal_blocker(window).is_some() {
            return None;
        }
        let part = self.windows.caption_of(window)?.part_at(local)?;
        Some((window, part))
    }
}

impl InputCtx<'_> {
    pub(crate) fn caption_follows_pointer(&mut self, at: Point<f64, Logical>) {
        let Some(pointer) = self.seats.get(self.input.seat).map(|seat| seat.pointer()) else {
            return;
        };
        if pointer.grabbed() || self.windows.captions.pressed().is_some() {
            return;
        }
        let free = pointer.buttons().is_empty();
        let hovered = free.then(|| input_ref!(self).caption_at(at)).flatten();
        windows_ctx!(self).update_caption(|captions| captions.hover(hovered));
        let shape = match hovered {
            Some((_, Part::Edge(edges))) => Some(resize_cursor(edges)),
            Some(_) => None,
            None => free
                .then(|| input_ref!(self).pane_divider_at(at))
                .flatten()
                .map(|(_, divider)| match divider.axis {
                    Axis::Horizontal => CursorShape::ColResize,
                    Axis::Vertical => CursorShape::RowResize,
                }),
        };
        if self.cursor.decorate(shape) {
            self.backend.cursor_changed(&mut parts!(self));
            self.frames.request_all();
        }
    }
}

impl WindowsCtx<'_> {
    pub(crate) fn press_caption(&mut self, code: u32, at: Point<f64, Logical>, time: Duration) {
        if self.windows.desktop.locked() {
            return;
        }
        let Some((window, part)) = input_ref!(self).caption_at(at) else {
            return;
        };
        match (code, part) {
            (BTN_MIDDLE, Part::Tab(index)) => self.close_strip_tab(window, index),
            (BTN_LEFT, Part::Edge(edges)) => self.start_resize(window, edges, at),
            (BTN_LEFT, Part::Title) => {
                if self.windows.captions.title_pressed(window, at, time) {
                    return self.toggle_maximized(window);
                }
                person!(self).set_pointer_grab(TitleGrab { window, from: at }, GrabFocus::Clear);
            }
            (BTN_LEFT, Part::Tab(index)) => {
                self.update_caption(|captions| {
                    captions.press(Some((window, Lit::Tab(index))));
                    captions.hover(Some((window, Part::Tab(index))));
                });
                person!(self).set_pointer_grab(
                    TabGrab {
                        window,
                        index,
                        from: at,
                        dragging: false,
                        torn: false,
                    },
                    GrabFocus::Clear,
                );
            }
            (BTN_LEFT, part) => {
                let Some(lit) = Lit::of(part) else {
                    return;
                };
                self.update_caption(|captions| {
                    captions.press(Some((window, lit)));
                    captions.hover(Some((window, part)));
                });
                person!(self).set_pointer_grab(
                    LitGrab {
                        window,
                        part,
                        released_inside: false,
                    },
                    GrabFocus::Clear,
                );
            }
            _ => {}
        }
    }
}

#[derive(Debug)]
struct TitleGrab {
    window: WindowId,
    from: Point<f64, Logical>,
}

impl PointerGrab<Compositor> for TitleGrab {
    fn motion(&mut self, pointer: &mut PointerHandle<'_, Compositor>, motion: &Motion) {
        pointer.motion(&Motion {
            under: None,
            ..*motion
        });
        let travel = motion.location - self.from;
        if travel.x.hypot(travel.y) > DRAG_SLOP {
            let state = pointer.state();
            let tearing =
                state.windows.group_of(self.window).is_some() && input_ref!(state).holds_shift();
            match tearing {
                true => windows_ctx!(state).tear_member(self.window, motion.location),
                false => windows_ctx!(state).start_move(self.window, self.from),
            }
        }
    }

    fn button(&mut self, pointer: &mut PointerHandle<'_, Compositor>, button: &Pressed) {
        release(pointer, button);
    }
}

#[derive(Debug)]
struct TabGrab {
    window: WindowId,
    index: usize,
    from: Point<f64, Logical>,
    dragging: bool,
    torn: bool,
}

impl TabGrab {
    fn in_strip(&self, state: &Compositor, at: Point<f64, Logical>) -> bool {
        input_ref!(state)
            .caption_at(at)
            .is_some_and(|(window, part)| {
                window == self.window
                    && matches!(
                        part,
                        Part::Tab(_) | Part::CloseTab(_) | Part::NewTab | Part::Title
                    )
            })
    }
}

impl PointerGrab<Compositor> for TabGrab {
    fn motion(&mut self, pointer: &mut PointerHandle<'_, Compositor>, motion: &Motion) {
        pointer.motion(&Motion {
            under: None,
            ..*motion
        });
        let at = motion.location;
        let travel = at - self.from;
        if self.torn || !self.dragging && travel.x.hypot(travel.y) <= DRAG_SLOP {
            return;
        }
        let state = pointer.state();
        if !self.dragging {
            self.dragging = true;
            windows_ctx!(state).update_caption(|captions| captions.press(None));
        }
        if self.in_strip(state, at) {
            let origin = state
                .windows
                .desktop
                .window(self.window)
                .map(|record| record.geometry().loc.to_f64());
            let slot = origin.and_then(|origin| {
                state
                    .windows
                    .caption_of(self.window)?
                    .slot_at(at.x - origin.x)
            });
            if let Some(slot) = slot {
                self.index = windows_ctx!(state).move_strip_tab(self.window, self.index, slot);
            }
            return;
        }
        self.torn = true;
        windows_ctx!(state).tear_strip_tab(self.window, self.index, at);
    }

    fn button(&mut self, pointer: &mut PointerHandle<'_, Compositor>, button: &Pressed) {
        release(pointer, button);
    }

    fn ended(&mut self, state: &mut Compositor) {
        windows_ctx!(state).update_caption(|captions| captions.press(None));
        if !self.dragging {
            windows_ctx!(state).activate_strip_tab(self.window, self.index);
        }
    }
}

#[derive(Debug)]
struct LitGrab {
    window: WindowId,
    part: Part,
    released_inside: bool,
}

impl LitGrab {
    fn inside(&self, state: &Compositor, at: Point<f64, Logical>) -> bool {
        input_ref!(state).caption_at(at) == Some((self.window, self.part))
    }
}

impl PointerGrab<Compositor> for LitGrab {
    fn motion(&mut self, pointer: &mut PointerHandle<'_, Compositor>, motion: &Motion) {
        pointer.motion(&Motion {
            under: None,
            ..*motion
        });
        let state = pointer.state();
        let hovered = self
            .inside(state, motion.location)
            .then_some((self.window, self.part));
        windows_ctx!(state).update_caption(|captions| captions.hover(hovered));
    }

    fn button(&mut self, pointer: &mut PointerHandle<'_, Compositor>, button: &Pressed) {
        if button.press == Press::Released && button.code == BTN_LEFT {
            let at = pointer.location();
            self.released_inside = self.inside(pointer.state(), at);
        }
        release(pointer, button);
    }

    fn ended(&mut self, state: &mut Compositor) {
        windows_ctx!(state).update_caption(|captions| captions.press(None));
        if self.released_inside
            && let Some(lit) = Lit::of(self.part)
        {
            windows_ctx!(state).caption_clicked(self.window, lit);
        }
    }
}

fn resize_cursor(edges: Edges) -> CursorShape {
    match edges {
        Edges::TOP_LEFT => CursorShape::NwResize,
        Edges::TOP_RIGHT => CursorShape::NeResize,
        Edges::BOTTOM_LEFT => CursorShape::SwResize,
        Edges::BOTTOM_RIGHT => CursorShape::SeResize,
        Edges::TOP => CursorShape::NResize,
        Edges::BOTTOM => CursorShape::SResize,
        Edges::LEFT => CursorShape::WResize,
        Edges::RIGHT => CursorShape::EResize,
        _ => CursorShape::Default,
    }
}
