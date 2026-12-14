use rikka_types::{Point, Rect};
use rikka_ui::{PaintCtx, Quad};

const FILL: f32 = 0.2;
const EDGE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marquee {
    pub from: Point,
    pub to: Point,
}

impl Marquee {
    #[must_use]
    pub fn at(point: Point) -> Self {
        Self {
            from: point,
            to: point,
        }
    }

    #[must_use]
    pub fn rect(self) -> Rect {
        Rect::new(
            self.from.x.min(self.to.x),
            self.from.y.min(self.to.y),
            (self.from.x - self.to.x).abs(),
            (self.from.y - self.to.y).abs(),
        )
    }
}

pub fn paint_marquee(ctx: &mut PaintCtx<'_>, rect: Rect) {
    let accent = ctx.theme().palette().accent;
    let rect = ctx.snap_rect(rect);
    ctx.draw_quad(
        Quad::new(rect)
            .fill(accent.scale_alpha(FILL))
            .stroke(EDGE, accent),
    );
}
