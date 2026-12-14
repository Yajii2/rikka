use rikka_figure::{Lettering, Look, Pen, Shape, ShapeKind, TextAlign};
use rikka_text::NOTO_SANS_JP;
use rikka_types::{Color, Point};

use rikka_effects::Kind;

use crate::effect_slot::EffectSlot;
use crate::graphic::Art;
use crate::placement::Placement;
use crate::project::Format;
use crate::region::{Area, Region};

const SHAPE_SHARE: f32 = 0.3;
const RANGE_SHARE: f32 = 0.4;
const LINE_SHARE: f32 = 0.25;
const TEXT_SHARE: f32 = 0.075;
const PEN_SHARE: f32 = 0.0075;
const EDGE_SHARE: f32 = 0.09;
const SMALLEST_TEXT: f32 = 8.0;
const SHAPE_FILL: Color = Color::rgb(0.24, 0.52, 0.96);
const ARROW_INK: Color = Color::rgb(0.95, 0.27, 0.23);

impl Format {
    #[must_use]
    pub fn short_side(&self) -> f32 {
        self.width.min(self.height) as f32
    }
}

impl Placement {
    #[must_use]
    pub fn at(format: Format, at: Point) -> Placement {
        Placement {
            x: at.x - format.width as f32 / 2.0,
            y: at.y - format.height as f32 / 2.0,
            ..Placement::default()
        }
    }

    #[must_use]
    pub fn spanning(format: Format, from: Point, to: Point) -> (f32, f32, Placement) {
        let center = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
        (
            (to.x - from.x).abs(),
            (to.y - from.y).abs(),
            Placement::at(format, center),
        )
    }
}

#[must_use]
pub fn outline_width(size: f32) -> f32 {
    (size * EDGE_SHARE).round().max(1.0)
}

fn shape_size(kind: ShapeKind, side: f32) -> (f32, f32) {
    match kind {
        ShapeKind::Rectangle | ShapeKind::RoundedRectangle => (side * 16.0 / 9.0, side),
        ShapeKind::Ellipse | ShapeKind::Triangle | ShapeKind::Polygon | ShapeKind::Star => {
            (side, side)
        }
    }
}

#[must_use]
pub fn lettering(format: Format, text: &str) -> Lettering {
    let size = (format.height as f32 * TEXT_SHARE)
        .round()
        .max(SMALLEST_TEXT);
    Lettering {
        text: text.to_owned(),
        font: NOTO_SANS_JP.to_owned(),
        size,
        weight: Lettering::BOLD,
        align: TextAlign::Center,
        color: Color::WHITE,
        outlines: vec![Pen::new(Color::BLACK, outline_width(size))],
        ..Lettering::default()
    }
}

impl Art {
    #[must_use]
    pub fn shaped(kind: ShapeKind, width: f32, height: f32) -> Art {
        Art::Shape {
            shape: Shape::from(kind),
            width,
            height,
            look: Look {
                fill: Some(SHAPE_FILL),
                outline: None,
            },
        }
    }

    #[must_use]
    pub fn starting_shape(kind: ShapeKind, format: Format) -> Art {
        let (width, height) = shape_size(kind, format.short_side() * SHAPE_SHARE);
        Art::shaped(kind, width, height)
    }

    #[must_use]
    pub fn line(format: Format, reach: Point, arrow: bool) -> Art {
        Art::Line {
            reach,
            pen: Pen::new(
                match arrow {
                    true => ARROW_INK,
                    false => Color::WHITE,
                },
                (format.short_side() * PEN_SHARE).round().max(1.0),
            ),
            arrow,
        }
    }

    #[must_use]
    pub fn starting_line(format: Format, arrow: bool) -> Art {
        Art::line(
            format,
            Point::new(format.width as f32 * LINE_SHARE, 0.0),
            arrow,
        )
    }
}

impl Region {
    #[must_use]
    pub fn starting_effect() -> EffectSlot {
        EffectSlot::new(Kind::GaussianBlur.default_effect())
    }
}

impl Area {
    #[must_use]
    pub fn starting(kind: ShapeKind, format: Format) -> Area {
        let (width, height) = shape_size(kind, format.short_side() * RANGE_SHARE);
        Area::Shape {
            shape: Shape::from(kind),
            width,
            height,
        }
    }
}
