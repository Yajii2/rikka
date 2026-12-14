use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Rect, Size};
use rikka_ui::*;
use rikka_widgets::*;

const VIEW: Size = Size::new(480.0, 300.0);
const SETTLED: Duration = Duration::from_secs(2);
const TILE: f32 = 100.0;
const CONTENT: f32 = 20.0;
const CELLS: usize = 6;

type Watch = Rc<Cell<Rect>>;
type Shape = fn(&Watch) -> Element;

struct Hugging {
    at: Watch,
}

impl Widget for Hugging {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row()
    }

    fn paint(&self, _state: &mut (), ctx: &mut PaintCtx<'_>) {
        self.at.set(ctx.bounds());
    }
}

fn hugging(at: &Watch) -> Element {
    Element::with_children(
        Hugging { at: at.clone() },
        vec![
            spacer()
                .width(Length::px(CONTENT))
                .height(Length::px(CONTENT))
                .build(),
        ],
    )
}

#[derive(State)]
struct Page {
    shape: Shape,
    at: Watch,
}

fn page_view(page: &Page) -> impl View {
    (page.shape)(&page.at)
}

fn tiles(at: &Watch) -> Element {
    let at = at.clone();
    lazy_tiles(Length::px(TILE), CELLS, move |_| hugging(&at))
        .fill()
        .build()
}

fn named_column(at: &Watch) -> Element {
    let at = at.clone();
    lazy_column(CELLS, move |_| hugging(&at))
        .named(|index| index as u64)
        .fill()
        .build()
}

fn painted(shape: Shape) -> Rect {
    let mut ui = TypedUi::new(
        Page {
            shape,
            at: Watch::default(),
        },
        page_view,
        Theme::dark(),
    );
    ui.set_viewport(VIEW, 1.0);
    let mut scene = Scene::new();
    let start = Instant::now();
    ui.render(Rendering::new(&mut scene).with_time(start));
    ui.request_frame();
    ui.render(Rendering::new(&mut scene).with_time(start + SETTLED));
    ui.state().at.get()
}

#[test]
fn hugging_cells_fill_their_slot() {
    let cases: [(&str, Shape, f32); 2] = [
        ("tiles", tiles, TILE),
        ("named column", named_column, VIEW.width),
    ];
    for (name, shape, slot) in cases {
        let cell = painted(shape);
        assert_eq!(cell.width(), slot, "{name}: cell width");
        assert_eq!(cell.height(), CONTENT, "{name}: cell height");
    }
}
