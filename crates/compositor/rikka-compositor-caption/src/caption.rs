use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_compositor_tiling::Edges;
use rikka_theme::caption;
use rikka_types::ResizeEdge;

use crate::button::Button;
use crate::part::Part;
use crate::tabs::TabRow;

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    size: Size<f64, Logical>,
    reach: f64,
    resizable: bool,
    maximized: bool,
    bar: Rect<f64, Logical>,
    framed: bool,
    buttons: bool,
    tabs: Option<TabRow>,
}

impl Caption {
    pub const BAR: i32 = caption::BAR as i32;

    pub const REACH: i32 = caption::RESIZE_REACH as i32;

    #[must_use]
    pub fn new(size: Size<i32, Logical>) -> Self {
        let size = size.to_f64();
        Self {
            size,
            reach: 0.0,
            resizable: true,
            maximized: false,
            bar: Rect::from_size(Size::new(size.w, f64::from(caption::HEIGHT))),
            framed: true,
            buttons: true,
            tabs: None,
        }
    }

    #[must_use]
    pub fn within(size: Size<i32, Logical>, well: Rect<i32, Logical>) -> Self {
        Self {
            bar: well.to_f64(),
            framed: false,
            ..Self::new(size)
        }
    }

    #[must_use]
    pub fn with_reach(mut self, reach: i32) -> Self {
        self.reach = f64::from(reach.max(0));
        self
    }

    #[must_use]
    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    #[must_use]
    pub fn with_maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    #[must_use]
    pub fn with_buttons(mut self, buttons: bool) -> Self {
        self.buttons = buttons;
        self
    }

    #[must_use]
    pub fn with_tabs(mut self, tabs: TabRow) -> Self {
        self.tabs = Some(tabs);
        self
    }

    pub fn is_framed(&self) -> bool {
        self.framed
    }

    pub fn tabs(&self) -> Option<&TabRow> {
        self.tabs.as_ref()
    }

    pub fn buttons(&self) -> impl Iterator<Item = (Button, Rect<f64, Logical>)> + '_ {
        let shown: [Option<Button>; 3] = match self.buttons {
            true => [
                Some(Button::Minimize),
                self.resizable.then_some(match self.maximized {
                    true => Button::Restore,
                    false => Button::Maximize,
                }),
                Some(Button::Close),
            ],
            false => [None; 3],
        };
        let count = shown.iter().flatten().count();
        let width = f64::from(caption::BUTTON_WIDTH);
        let start = self.bar.loc.x + self.bar.size.w - width * count as f64;
        let bar = self.bar;
        shown
            .into_iter()
            .flatten()
            .enumerate()
            .map(move |(index, button)| {
                let rect = Rect::new(
                    Point::new(start + width * index as f64, bar.loc.y),
                    Size::new(width, bar.size.h),
                );
                (button, rect)
            })
    }

    #[must_use]
    pub fn bar(&self) -> Rect<f64, Logical> {
        self.bar
    }

    #[must_use]
    pub fn separator(&self) -> Option<Rect<f64, Logical>> {
        self.framed.then(|| {
            Rect::new(
                Point::new(0.0, f64::from(caption::HEIGHT)),
                Size::new(self.size.w, f64::from(caption::SEPARATOR)),
            )
        })
    }

    #[must_use]
    pub fn band(&self) -> Rect<f64, Logical> {
        match self.framed {
            true => Rect::from_size(Size::new(self.size.w, f64::from(Self::BAR))),
            false => self.bar,
        }
    }

    #[must_use]
    pub fn title(&self) -> Rect<f64, Logical> {
        let inset = match self.framed || self.tabs.is_none() {
            true => f64::from(caption::TITLE_INSET),
            false => 0.0,
        };
        let buttons = self.buttons().count() as f64 * f64::from(caption::BUTTON_WIDTH);
        Rect::new(
            Point::new(self.bar.loc.x + inset, self.bar.loc.y),
            Size::new(
                (self.bar.size.w - inset * 2.0 - buttons).max(0.0),
                self.bar.size.h,
            ),
        )
    }

    #[must_use]
    pub fn tab(&self, at: f64) -> Option<Rect<f64, Logical>> {
        let tabs = self.tabs.as_ref()?;
        Some(tabs.lane(self.title(), self.bar).tab(tabs, at))
    }

    #[must_use]
    pub fn close(&self, index: usize) -> Option<Rect<f64, Logical>> {
        let tabs = self.tabs.as_ref()?;
        tabs.lane(self.title(), self.bar).close(tabs, index)
    }

    #[must_use]
    pub fn new_tab(&self) -> Option<Rect<f64, Logical>> {
        let tabs = self.tabs.as_ref()?;
        tabs.lane(self.title(), self.bar).new_tab(tabs)
    }

    #[must_use]
    pub fn slot_at(&self, x: f64) -> Option<usize> {
        let tabs = self.tabs.as_ref()?;
        Some(tabs.lane(self.title(), self.bar).slot_at(tabs, x))
    }

    #[must_use]
    pub fn part_at(&self, at: Point<f64, Logical>) -> Option<Part> {
        let inside = at.x >= 0.0 && at.x < self.size.w && at.y >= 0.0 && at.y < self.size.h;
        if inside && !self.band().contains(at) {
            return None;
        }
        if let Some(edges) = self.edges_at(at) {
            return Some(Part::Edge(edges));
        }
        if !inside {
            return None;
        }
        if let Some((button, _)) = self.buttons().find(|(_, rect)| rect.contains(at)) {
            return Some(Part::Button(button));
        }
        let Some(tabs) = &self.tabs else {
            return Some(Part::Title);
        };
        let lane = tabs.lane(self.title(), self.bar);
        if lane.new_tab(tabs).is_some_and(|rect| rect.contains(at)) {
            return Some(Part::NewTab);
        }
        let Some(index) = lane.index_at(tabs, at) else {
            return Some(Part::Title);
        };
        match lane
            .close(tabs, index)
            .is_some_and(|rect| rect.contains(at))
        {
            true => Some(Part::CloseTab(index)),
            false => Some(Part::Tab(index)),
        }
    }

    fn edges_at(&self, at: Point<f64, Logical>) -> Option<Edges> {
        if self.reach <= 0.0 {
            return None;
        }
        let reach = self.reach as f32;
        let reached = rikka_types::Rect::new(
            -reach,
            -reach,
            self.size.w as f32 + reach * 2.0,
            self.size.h as f32 + reach * 2.0,
        );
        ResizeEdge::near(
            reached,
            rikka_types::Point::new(at.x as f32, at.y as f32),
            reach + caption::RESIZE_BORDER,
            reach + caption::RESIZE_CORNER,
        )
        .map(Edges::from)
    }
}
