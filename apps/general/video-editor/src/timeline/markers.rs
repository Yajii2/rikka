use rikka_app::prelude::*;
use video_editor_project::MarkerColor;

pub(crate) const FLAG: f32 = 8.0;
const RANGE: f32 = 3.0;
const STEM: f32 = 1.0;

pub(crate) fn color(color: MarkerColor) -> Color {
    let hue = match color {
        MarkerColor::Green => Hue::Green,
        MarkerColor::Red => Hue::Red,
        MarkerColor::Purple => Hue::Purple,
        MarkerColor::Orange => Hue::Orange,
        MarkerColor::Yellow => Hue::Yellow,
        MarkerColor::Blue => Hue::Blue,
        MarkerColor::Cyan => Hue::Cyan,
        MarkerColor::White => return palette().text,
    };
    theme().hue(hue)
}

pub(crate) fn paint_flag(ctx: &mut PaintCtx<'_>, x: f32, top: f32, bottom: f32, ink: Color) {
    ctx.draw_quad(
        Quad::new(Rect::new(x - FLAG / 2.0, top, FLAG, FLAG))
            .fill(ink)
            .radius(Corner::Detail),
    );
    if bottom > top + FLAG {
        ctx.draw_quad(
            Quad::new(Rect::new(
                x - STEM / 2.0,
                top + FLAG,
                STEM,
                bottom - top - FLAG,
            ))
            .fill(ink),
        );
    }
}

pub(crate) fn paint_range(ctx: &mut PaintCtx<'_>, from: f32, to: f32, top: f32, ink: Color) {
    if to <= from {
        return;
    }
    ctx.draw_quad(Quad::new(Rect::new(from, top, to - from, RANGE)).fill(ink));
}
