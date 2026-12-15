use rikka_compositor_geometry::{Logical, Physical, Point, Rect};
use rikka_renderer::Stroke;
use rikka_theme::Corner;
use rikka_types::{Color, CornerRadii, Rect as SceneRect, RoundedRect};

use super::edge::Edge;
use super::shadow::{Cast, Shading};
use super::tree::{Placement, physical};

const RADIUS: f32 = Corner::Window.radius();

const EDGE_WIDTH: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corners {
    top_left: bool,
    top_right: bool,
    bottom_right: bool,
    bottom_left: bool,
}

impl Corners {
    pub(crate) const ALL: Self = Self {
        top_left: true,
        top_right: true,
        bottom_right: true,
        bottom_left: true,
    };

    pub(crate) fn touching(inner: Rect<i32, Logical>, outer: Rect<i32, Logical>) -> Self {
        let left = inner.loc.x <= outer.loc.x;
        let top = inner.loc.y <= outer.loc.y;
        let right = inner.loc.x + inner.size.w >= outer.loc.x + outer.size.w;
        let bottom = inner.loc.y + inner.size.h >= outer.loc.y + outer.size.h;
        Self {
            top_left: top && left,
            top_right: top && right,
            bottom_right: bottom && right,
            bottom_left: bottom && left,
        }
    }

    fn radii(self, radius: f32) -> CornerRadii {
        let of = |rounded: bool| if rounded { radius } else { 0.0 };
        CornerRadii::new(
            of(self.top_left),
            of(self.top_right),
            of(self.bottom_right),
            of(self.bottom_left),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowShape {
    pub(crate) geometry: Rect<i32, Logical>,
    pub(crate) rounding: f32,
    pub(crate) corners: Corners,
    pub(crate) bounded: bool,
}

impl WindowShape {
    pub(crate) fn at_rest(geometry: Rect<i32, Logical>, rounded: bool) -> Self {
        Self {
            geometry,
            rounding: if rounded { 1.0 } else { 0.0 },
            corners: Corners::ALL,
            bounded: false,
        }
    }

    pub(crate) fn with_corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self
    }

    pub(crate) fn bounded(mut self) -> Self {
        self.bounded = true;
        self
    }

    fn rounding(self) -> f32 {
        self.rounding.clamp(0.0, 1.0)
    }

    pub(crate) fn radius(self) -> f32 {
        RADIUS * self.rounding()
    }

    pub(crate) fn place(self, placement: &Placement, drawn_at: Point<i32, Logical>) -> Shaped {
        let inset = (self.geometry.loc - drawn_at).to_f64();
        let rect = physical(
            placement.origin + inset,
            self.geometry.size.to_f64(),
            placement.scale,
        );
        let zoom = placement.scale.x.min(placement.scale.y) as f32;
        Shaped::new(self, rect, zoom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shaped {
    pub(crate) shape: WindowShape,
    pub(crate) area: RoundedRect,
    zoom: f32,
}

impl Shaped {
    pub(crate) fn new(shape: WindowShape, rect: Rect<i32, Physical>, zoom: f32) -> Self {
        Self {
            shape,
            area: RoundedRect::new(
                SceneRect::from(rect),
                shape.corners.radii(shape.radius() * zoom),
            ),
            zoom,
        }
    }

    pub(crate) fn clip(&self) -> Option<RoundedRect> {
        (self.shape.bounded || self.area.radii.max() > 0.0).then_some(self.area)
    }

    pub(crate) fn cast(&self, shading: &Shading, focus: f32, alpha: f32) -> Option<Cast> {
        shading.cast(self.area, self.zoom, focus, alpha * self.shape.rounding())
    }

    pub(crate) fn edge(&self, colour: Color, alpha: f32) -> Option<Edge> {
        let shown = colour.scale_alpha(self.shape.rounding() * alpha);
        (shown.a > 0.0).then(|| Edge {
            shape: self.area,
            fill: Color::TRANSPARENT,
            stroke: Stroke::new((EDGE_WIDTH * self.zoom).round().max(1.0), shown),
            clip: None,
        })
    }
}
