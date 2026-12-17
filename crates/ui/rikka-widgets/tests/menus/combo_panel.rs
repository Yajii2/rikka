use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Modifiers, Point, PointerButton, Rect, Size};
use rikka_ui::*;
use rikka_widgets::{column, *};

const VIEW: Size = Size::new(480.0, 800.0);
const NARROW: f32 = 64.0;
const TRIGGER: Point = Point::new(10.0 + NARROW / 2.0, 24.0);
const FRAME: Duration = Duration::from_millis(16);
const FRAMES: usize = 20;
const FIRST_FRAMES: usize = 2;
const TIP_WAITS: [u64; 4] = [600, 700, 900, 1300];
const VISIBLE_ROWS: usize = 12;
const LONG: &str = "Lighting Left Arm Wrist Elbow Shoulder Rotation Twist Adjust";

#[derive(State)]
struct Morphs {
    lead: Option<String>,
    names: Vec<String>,
    chosen: Option<usize>,
}

fn morphs_view(morphs: &Morphs) -> impl View {
    let picker = match morphs.lead.clone() {
        Some(lead) => combo(morphs.chosen).option(lead),
        None => combo(morphs.chosen),
    };
    column! {
        picker
            .options(morphs.names.clone())
            .on_select(|morphs: &mut Morphs, row: usize| morphs.chosen = Some(row))
            .width(NARROW);
    }
    .padding(10.0)
    .fill()
}

struct Picker {
    ui: TypedUi<Morphs>,
    scene: Scene,
    now: Instant,
}

impl Picker {
    fn new(names: &[&str], chosen: Option<usize>) -> Picker {
        Picker::led(None, names, chosen)
    }

    fn led(lead: Option<&str>, names: &[&str], chosen: Option<usize>) -> Picker {
        let lead = lead.map(str::to_owned);
        let names = names.iter().map(ToString::to_string).collect();
        let morphs = Morphs {
            lead,
            names,
            chosen,
        };
        let mut ui = TypedUi::new(morphs, morphs_view, Theme::dark());
        ui.set_viewport(VIEW, 1.0);
        let mut picker = Picker {
            ui,
            scene: Scene::new(),
            now: Instant::now(),
        };
        picker.settle();
        picker
    }

    fn opened(names: &[&str], chosen: Option<usize>) -> Picker {
        let mut picker = Picker::new(names, chosen);
        picker.click(TRIGGER);
        picker
    }

    fn settle(&mut self) {
        self.now = self.now.max(Instant::now());
        for _ in 0..FRAMES {
            self.now += FRAME;
            self.ui
                .render(Rendering::new(&mut self.scene).with_time(self.now));
        }
    }

    fn click(&mut self, position: Point) {
        self.press(position);
        self.settle();
    }

    fn press(&mut self, position: Point) {
        let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
        for event in [
            Event::PointerMoved(position),
            Event::PointerPressed {
                position,
                button,
                modifiers,
            },
            Event::PointerReleased {
                position,
                button,
                modifiers,
            },
        ] {
            self.ui.handle_event(event);
        }
        self.now = self.now.max(Instant::now());
        for _ in 0..FIRST_FRAMES {
            self.now += FRAME;
            self.ui
                .render(Rendering::new(&mut self.scene).with_time(self.now));
        }
    }

    fn hover(&mut self, at: Point) {
        self.ui.handle_event(Event::PointerMoved(at));
        let from = self.now.max(Instant::now());
        for millis in TIP_WAITS {
            self.now = from + Duration::from_millis(millis);
            self.ui
                .render(Rendering::new(&mut self.scene).with_time(self.now));
        }
    }

    fn texts(&self, opening: &str) -> Vec<Rect> {
        self.ui
            .dump()
            .lines()
            .filter_map(|line| {
                let drawn = line.trim().strip_prefix("· text [")?;
                let (rect, content) = drawn.split_once("] ")?;
                content.starts_with(opening).then(|| parse_rect(rect))
            })
            .collect()
    }

    fn whole(&self, label: &str) -> usize {
        self.texts(&format!("{label:?}")).len()
    }

    fn listed(&self, start: &str) -> Vec<Rect> {
        let below = TRIGGER.y + 12.0;
        let mut rows = self.texts(&format!("\"{start}"));
        rows.retain(|row| row.y() > below);
        rows
    }
}

fn parse_rect(rect: &str) -> Rect {
    let numbers: Vec<f32> = rect
        .split([' ', 'x'])
        .map(|number| number.parse().expect("number in dump"))
        .collect();
    Rect::new(numbers[0], numbers[1], numbers[2], numbers[3])
}

#[test]
fn panel_widens_past_a_narrow_trigger_to_fit_its_options() {
    let mut picker = Picker::opened(&["Eye2", "Lighting Left Arm", "Lighting Right Arm"], None);
    let row = picker.listed("Lighting Right Arm");
    let row = row.first().expect("option row drawn");
    picker.click(Point::new(10.0 + NARROW + 40.0, row.center().y));
    assert_eq!(picker.ui.state().chosen, Some(2));
}

#[test]
fn options_follow_a_leading_option() {
    let mut picker = Picker::led(Some("Follow system"), &["English", "Japanese"], None);
    picker.click(TRIGGER);
    assert_eq!(
        picker.listed("Follow system").len(),
        1,
        "leading option kept"
    );
    let row = picker.listed("Japanese");
    let row = row.first().expect("option row drawn");
    picker.click(Point::new(10.0 + NARROW + 40.0, row.center().y));
    assert_eq!(picker.ui.state().chosen, Some(2));
}

#[test]
fn long_lists_show_twelve_rows_around_the_choice() {
    let names: Vec<String> = (0..40).map(|index| format!("Morph {index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut picker = Picker::new(&names, Some(30));
    picker.press(TRIGGER);
    assert!(
        !picker.listed("Morph 30\"").is_empty(),
        "chosen row shown as the panel appears"
    );

    picker.settle();
    let shown = picker.listed("Morph").len();
    assert!(
        (VISIBLE_ROWS..=VISIBLE_ROWS + 2).contains(&shown),
        "{shown} rows shown"
    );
}

#[test]
fn elided_names_show_whole_on_hover() {
    let mut closed = Picker::new(&["Eye2", LONG], Some(1));
    assert_eq!(closed.whole(LONG), 0);
    closed.hover(TRIGGER);
    assert_eq!(closed.whole(LONG), 1, "trigger tooltip");

    let mut open = Picker::opened(&["Eye2", LONG], None);
    let row = open.listed("Lighting");
    let row = row.first().expect("long row drawn");
    assert_eq!(open.whole(LONG), 0);
    open.hover(Point::new(10.0 + NARROW + 40.0, row.center().y));
    assert_eq!(open.whole(LONG), 1, "option tooltip");

    let short = open.listed("Eye2");
    let short = short.first().expect("short row drawn");
    open.hover(Point::new(10.0 + NARROW + 40.0, short.center().y));
    assert_eq!(open.whole("Eye2"), 1, "short option has no tooltip");
}
