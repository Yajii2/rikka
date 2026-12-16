use std::time::Instant;

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Modifiers, Point, PointerButton, Size};
use rikka_ui::*;
use rikka_widgets::{column, *};

const VIEW: Size = Size::new(400.0, 300.0);
const HEADER: f32 = 40.0;

struct Block {
    height: Length,
}

impl Widget for Block {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(Length::FILL, self.height)
    }
}

#[derive(State)]
struct Pane {
    focused: usize,
    pressed: usize,
}

impl Pane {
    fn focus(&mut self) {
        self.focused += 1;
    }

    fn press(&mut self) {
        self.pressed += 1;
    }
}

fn pane_view(_: &Pane) -> Element {
    press_within(column! {
        button("保存").on_press(Pane::press).height(HEADER);
        Element::new(Block { height: Length::FILL }).grow(1.0);
    })
    .on_press(Pane::focus)
    .fill()
    .build()
}

fn opened() -> TypedUi<Pane> {
    let pane = Pane {
        focused: 0,
        pressed: 0,
    };
    let mut ui = TypedUi::new(pane, pane_view, Theme::dark());
    ui.set_viewport(VIEW, 1.0);
    ui.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
    ui
}

fn click(ui: &mut TypedUi<Pane>, position: Point) {
    let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
    ui.handle_event(Event::PointerPressed {
        position,
        button,
        modifiers,
    });
    ui.handle_event(Event::PointerReleased {
        position,
        button,
        modifiers,
    });
}

#[test]
fn hugging_content_fills_the_whole_area() {
    let ui = opened();
    let filled = ui
        .dump()
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("Block ["))
        .map(str::to_owned);
    let expected = format!(
        "Block [0.00 {HEADER:.2} {:.2}x{:.2}]",
        VIEW.width,
        VIEW.height - HEADER
    );
    assert!(
        filled
            .as_deref()
            .is_some_and(|line| line.starts_with(&expected)),
        "{filled:?} should start with {expected}"
    );
}

#[test]
fn presses_inside_are_seen_without_being_taken() {
    let mut ui = opened();
    click(&mut ui, Point::new(VIEW.width / 2.0, HEADER / 2.0));
    click(&mut ui, Point::new(VIEW.width / 2.0, VIEW.height - 10.0));
    assert_eq!((ui.state().focused, ui.state().pressed), (2, 1));
}
