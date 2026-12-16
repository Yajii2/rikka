use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Point, Size};
use rikka_ui::*;
use rikka_widgets::*;

use crate::common::{UNCOVERED, pixel, renderer};

const VIEW: u32 = 200;
const ROW: f32 = 40.0;
const ROWS: usize = 4;
const SELECTED: usize = 1;
const SETTLED: Duration = Duration::from_secs(2);

#[derive(State)]
struct Rows {
    pressable: bool,
}

fn rows_view(rows: &Rows) -> Element {
    let pressable = rows.pressable;
    lazy_column(ROWS, move |_| {
        let cell = container(spacer()).height(Length::px(ROW)).fill_width();
        match pressable {
            true => cell.on_press(|_: &mut Rows| {}).build(),
            false => cell.build(),
        }
    })
    .uniform(Length::px(ROW))
    .selected(Some(SELECTED))
    .lit(true)
    .fill()
    .build()
}

fn under_pointer(pressable: bool, row: usize) -> (u8, u8, u8, u8) {
    let mut renderer = renderer();
    let mut target = renderer.create_target(VIEW, VIEW).unwrap();
    let mut scene = Scene::new();
    let mut ui = TypedUi::new(Rows { pressable }, rows_view, Theme::dark());
    ui.set_background(Some(UNCOVERED));
    ui.set_viewport(Size::new(VIEW as f32, VIEW as f32), 1.0);
    let start = Instant::now();
    ui.render(Rendering::new(&mut scene).with_time(start));

    let at = Point::new(VIEW as f32 / 2.0, (row as f32 + 0.5) * ROW);
    ui.handle_event(Event::PointerMoved(at));
    ui.render(Rendering::new(&mut scene).with_time(start));
    ui.request_frame();
    ui.render(Rendering::new(&mut scene).with_time(start + SETTLED));

    renderer.draw(&mut scene, &mut target).unwrap();
    let pixels = renderer.read_pixels(&mut target).unwrap();
    pixel(&pixels, VIEW as usize, at.x as usize, at.y as usize)
}

#[test]
fn pressable_cells_leave_highlights_to_the_collection() {
    for (name, row) in [("selected", SELECTED), ("hovered", SELECTED + 1)] {
        let plain = under_pointer(false, row);
        assert_ne!(
            plain,
            (255, 0, 0, 255),
            "{name}: the collection lights the row"
        );
        assert_eq!(under_pointer(true, row), plain, "{name}: one highlight");
    }
}
