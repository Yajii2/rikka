use std::f32::consts::FRAC_PI_2;

use rikka_symbols::MaterialSymbol;
use rikka_text::IconSpec;
use rikka_types::{Color, Point, Rect, Size};
use rikka_ui::{Element, ImageSource, Layout, Length, PaintCtx, Sprite, Widget, motion};

const CHEVRON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960"><path fill="#fff" d="M504-480 320-664l56-56 240 240-240 240-56-56 184-184Z"/></svg>"##;

const TWISTIE_TURN: &str = "twistie";

const EXPAND_TURN: &str = "expand-chevron";

const EXPAND_TRAVEL: f32 = 0.4;

thread_local! {
    static SHAPE: ImageSource = ImageSource::vector(CHEVRON);
}

pub fn twistie(open: bool, side: f32, color: Color) -> Element {
    Element::new(Disclosure {
        placement: Placement::Leading,
        open,
        side,
        color,
    })
}

pub fn expand_chevron(open: bool, side: f32, color: Color) -> Element {
    Element::new(Disclosure {
        placement: Placement::Trailing,
        open,
        side,
        color,
    })
}

pub fn paint_twistie(ctx: &mut PaintCtx<'_>, rect: Rect, open: bool, color: Color) {
    let progress = ctx.animate_curve(TWISTIE_TURN, if open { 1.0 } else { 0.0 }, motion::MORPH);
    let shape = SHAPE.with(Clone::clone);
    ctx.draw_sprite(
        Sprite::new(rect, shape)
            .turned(progress * FRAC_PI_2)
            .tinted(color),
    );
}

pub fn paint_expand_chevron(ctx: &mut PaintCtx<'_>, rect: Rect, open: bool, color: Color) {
    let turn = ctx.animate_curve(EXPAND_TURN, if open { 1.0 } else { 0.0 }, motion::MORPH);
    let side = rect.size.min_side();
    let center = rect.center();
    let travel = side * EXPAND_TRAVEL;
    for (glyph, alpha, offset) in [
        (MaterialSymbol::EXPAND_MORE, 1.0 - turn, turn * travel),
        (MaterialSymbol::EXPAND_LESS, turn, (turn - 1.0) * travel),
    ] {
        if alpha <= 0.0 {
            continue;
        }
        ctx.draw_icon(
            Rect::from_center(
                Point::new(center.x, center.y + offset),
                Size::new(side, side),
            ),
            IconSpec::new(glyph.codepoint(), side),
            color.scale_alpha(alpha),
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placement {
    Leading,
    Trailing,
}

#[derive(Debug)]
pub struct Disclosure {
    placement: Placement,
    open: bool,
    side: f32,
    color: Color,
}

impl Widget for Disclosure {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(Length::px(self.side), Length::px(self.side))
    }

    fn paint(&self, (): &mut (), ctx: &mut PaintCtx<'_>) {
        let bounds = ctx.bounds();
        match self.placement {
            Placement::Leading => paint_twistie(ctx, bounds, self.open, self.color),
            Placement::Trailing => paint_expand_chevron(ctx, bounds, self.open, self.color),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.placement == other.placement
            && self.open == other.open
            && self.side == other.side
            && self.color == other.color
    }
}
