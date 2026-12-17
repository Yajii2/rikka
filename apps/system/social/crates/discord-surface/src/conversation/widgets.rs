use std::sync::Arc;
use std::time::Instant;

use rikka_app::prelude::*;
use rikka_ui::{Element, Handler, Layout};
use social_lightbox::Frames;

pub(crate) fn context_row(aim: Handler<(Modifiers,)>, body: impl View) -> Element {
    Element::with_children(ContextRow { aim }, vec![body.build()])
}

struct ContextRow {
    aim: Handler<(Modifiers,)>,
}

impl Widget for ContextRow {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column()
    }

    fn event(&self, (): &mut (), event: &Event, ctx: &mut EventCtx<'_>) {
        if let Event::PointerPressed {
            button: PointerButton::Secondary,
            modifiers,
            ..
        } = *event
        {
            ctx.call(&self.aim, (modifiers,));
        }
    }

    fn debug_name(&self) -> &'static str {
        "ContextRow"
    }
}

pub(crate) fn tap(body: impl View, press: Handler<(Modifiers,)>) -> Element {
    Element::with_children(Tap { press }, vec![body.build()])
}

struct Tap {
    press: Handler<(Modifiers,)>,
}

impl Widget for Tap {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column()
    }

    fn behavior(&self, (): &()) -> Behavior {
        Behavior::TRACKS_HOVER
    }

    fn paint(&self, (): &mut (), ctx: &mut PaintCtx<'_>) {
        if ctx.hovered() {
            let fill = ctx.theme().hover_layer();
            ctx.draw_quad(Quad::new(ctx.bounds()).fill(fill).radius(Corner::Item));
        }
    }

    fn event(&self, (): &mut (), event: &Event, ctx: &mut EventCtx<'_>) {
        match *event {
            Event::PointerEntered | Event::PointerExited => ctx.request_paint(),
            Event::PointerPressed {
                button: PointerButton::Primary,
                ..
            } => ctx.set_handled(),
            Event::PointerReleased {
                button: PointerButton::Primary,
                position,
                modifiers,
            } if ctx.bounds().contains(position) => {
                ctx.call(&self.press, (modifiers,));
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn cursor(&self, (): &(), _bounds: Rect, _point: Point) -> Option<CursorShape> {
        Some(CursorShape::Pointer)
    }
}

pub(crate) fn animated(frames: Arc<Frames>, fit: ImageFit) -> Element {
    Element::new(Animated { frames, fit })
}

struct Animated {
    frames: Arc<Frames>,
    fit: ImageFit,
}

impl Widget for Animated {
    type State = Option<Instant>;

    fn layout(&self) -> Layout {
        Layout::DEFAULT
    }

    fn paint(&self, started: &mut Option<Instant>, ctx: &mut PaintCtx<'_>) {
        let rect = fitted(ctx.bounds(), self.frames.size, self.fit);
        self.frames.paint(started, rect, ctx);
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.frames, &other.frames) && self.fit == other.fit
    }
}

pub(crate) fn fitted(bounds: Rect, natural: Size, fit: ImageFit) -> Rect {
    if natural.width <= 0.0 || natural.height <= 0.0 {
        return bounds;
    }
    let across = bounds.width() / natural.width;
    let down = bounds.height() / natural.height;
    let scale = match fit {
        ImageFit::Cover => across.max(down),
        _ => across.min(down),
    };
    Rect::from_center(
        bounds.center(),
        Size::new(natural.width * scale, natural.height * scale),
    )
}
