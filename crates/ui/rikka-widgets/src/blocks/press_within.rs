use rikka_ui::{
    Action, Align, Behavior, Element, Event, EventCtx, IntoHandler, Layout, Style, Styled, View,
    Widget,
};

#[must_use]
pub struct PressWithin {
    child: Option<Element>,
    on_press: Action,
    style: Style,
}

pub fn press_within(child: impl View) -> PressWithin {
    PressWithin {
        child: Some(child.build().grow(1.0)),
        on_press: Action::default(),
        style: Style::default(),
    }
}

impl PressWithin {
    pub fn on_press<Marker>(mut self, handler: impl IntoHandler<(), (), Marker>) -> Self {
        self.on_press = Action::new(handler);
        self
    }
}

impl Widget for PressWithin {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column()
            .align_items(Align::Stretch)
            .with(&self.style)
    }

    fn behavior(&self, (): &()) -> Behavior {
        Behavior::INTERCEPTS
    }

    fn event(&self, (): &mut (), event: &Event, ctx: &mut EventCtx<'_>) {
        if let Event::PointerPressed { .. } = event {
            ctx.act(&self.on_press, ());
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.on_press == other.on_press && self.style == other.style
    }
}

impl View for PressWithin {
    fn build(mut self) -> Element {
        let children = self.child.take().into_iter().collect();
        Element::with_children(self, children)
    }
}

impl Styled for PressWithin {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl std::fmt::Debug for PressWithin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PressWithin").finish_non_exhaustive()
    }
}
