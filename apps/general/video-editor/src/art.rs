use rikka_figure::{Shape, ShapeKind};
use rikka_types::Point;
use video_editor_project::{Area, Art, Format, Graphic, Placement, Region, lettering};

use crate::tool::Tool;

pub(crate) fn new_graphic(tool: Tool, format: Format, text: &str) -> Option<Graphic> {
    let art = match tool {
        Tool::Select | Tool::Anchor | Tool::Range(_) => return None,
        Tool::Text => Art::text(lettering(format, text)),
        Tool::Shape(kind) => Art::starting_shape(kind, format),
        Tool::Line | Tool::Arrow => Art::starting_line(format, tool == Tool::Arrow),
    };
    Some(Graphic::new(art))
}

pub(crate) fn drawn(tool: Tool, format: Format, from: Point, to: Point) -> Option<Graphic> {
    let (width, height, placement) = Placement::spanning(format, from, to);
    let art = match tool {
        Tool::Shape(kind) => Art::shaped(kind, width, height),
        Tool::Line | Tool::Arrow => Art::line(format, to - from, tool == Tool::Arrow),
        Tool::Select | Tool::Anchor | Tool::Text | Tool::Range(_) => return None,
    };
    Some(Graphic::new(art).with_placement(placement))
}

pub(crate) fn new_text(format: Format, at: Point, text: &str) -> Graphic {
    Graphic::new(Art::text(lettering(format, text))).with_placement(Placement::at(format, at))
}

pub(crate) fn range(shape: Option<ShapeKind>, format: Format) -> Region {
    match shape {
        Some(kind) => Region {
            area: Area::starting(kind, format),
            ..Region::whole()
        },
        None => Region::whole(),
    }
}

pub(crate) fn ranged(kind: ShapeKind, format: Format, from: Point, to: Point) -> Region {
    let (width, height, placement) = Placement::spanning(format, from, to);
    Region::shaped(Shape::from(kind), width, height).with_placement(placement)
}
