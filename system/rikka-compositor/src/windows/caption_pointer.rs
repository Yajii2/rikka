use std::time::Duration;

use rikka_compositor_caption::{Button, Part};
use rikka_compositor_desktop::WindowId;
use rikka_compositor_geometry::{Logical, Point};

const DOUBLE_PRESS_INTERVAL: Duration = Duration::from_millis(500);

const DOUBLE_PRESS_SLOP: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lit {
    Button(Button),
    Tab(usize),
    Close(usize),
    New,
}

impl Lit {
    pub(crate) fn of(part: Part) -> Option<Self> {
        match part {
            Part::Button(button) => Some(Self::Button(button)),
            Part::Tab(index) => Some(Self::Tab(index)),
            Part::CloseTab(index) => Some(Self::Close(index)),
            Part::NewTab => Some(Self::New),
            Part::Title | Part::Edge(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TitlePress {
    window: WindowId,
    at: Point<f64, Logical>,
    time: Duration,
}

#[derive(Debug, Default)]
pub(crate) struct CaptionPointer {
    hovered: Option<(WindowId, Part)>,
    pressed: Option<(WindowId, Lit)>,
    last_title: Option<TitlePress>,
}

impl CaptionPointer {
    pub(crate) fn hover(&mut self, hovered: Option<(WindowId, Part)>) {
        self.hovered = hovered;
    }

    pub(crate) fn press(&mut self, pressed: Option<(WindowId, Lit)>) {
        self.pressed = pressed;
    }

    pub(crate) fn lights(&self) -> [Option<(WindowId, Lit)>; 2] {
        [self.lit(), self.pressed]
    }

    pub(crate) fn pressed(&self) -> Option<(WindowId, Lit)> {
        self.pressed
    }

    pub(crate) fn lit(&self) -> Option<(WindowId, Lit)> {
        let hovered = self
            .hovered
            .and_then(|(window, part)| Some((window, Lit::of(part)?)));
        match (self.pressed, hovered) {
            (Some(pressed), Some(hovered)) => (pressed == hovered).then_some(pressed),
            (Some(_), None) => None,
            (None, hovered) => hovered,
        }
    }

    pub(crate) fn is_held(&self, window: WindowId, lit: Lit) -> bool {
        self.pressed == Some((window, lit)) && self.lit() == self.pressed
    }

    pub(crate) fn title_pressed(
        &mut self,
        window: WindowId,
        at: Point<f64, Logical>,
        time: Duration,
    ) -> bool {
        let doubled = self.last_title.is_some_and(|last| {
            last.window == window
                && time.saturating_sub(last.time) <= DOUBLE_PRESS_INTERVAL
                && (at.x - last.at.x).hypot(at.y - last.at.y) <= DOUBLE_PRESS_SLOP
        });
        self.last_title = (!doubled).then_some(TitlePress { window, at, time });
        doubled
    }

    pub(crate) fn forget(&mut self, window: WindowId) {
        if self.hovered.is_some_and(|(hovered, _)| hovered == window) {
            self.hovered = None;
        }
        if self.pressed.is_some_and(|(pressed, _)| pressed == window) {
            self.pressed = None;
        }
        if self.last_title.is_some_and(|last| last.window == window) {
            self.last_title = None;
        }
    }
}
