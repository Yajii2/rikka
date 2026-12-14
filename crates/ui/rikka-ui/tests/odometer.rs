use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_test_property::{Property, Source};
use rikka_theme::Theme;
use rikka_types::{Point, Rect, Size};
use rikka_ui::{
    Counting, Element, Layout, Length, Rendering, State, TextStyled, TypedUi, View, Widget, text,
};

const VIEWPORT: Size = Size::new(600.0, 60.0);
const FRAME: Duration = Duration::from_millis(16);
const SETTLE: Duration = Duration::from_secs(2);
const CARRIED: f32 = 240.0;
const ROLLED: Duration = Duration::from_millis(400);

#[derive(State)]
struct Reading {
    value: String,
    counting: Option<Counting>,
}

fn reading_view(reading: &Reading) -> impl View {
    let shown = text(reading.value.clone()).label().no_wrap();
    match reading.counting {
        Some(counting) => shown.odometer(counting),
        None => shown,
    }
}

struct Shown {
    ui: TypedUi<Reading>,
    scene: Scene,
}

impl Shown {
    fn new(value: &str, counting: Option<Counting>, now: Instant) -> Shown {
        let reading = Reading {
            value: value.to_owned(),
            counting,
        };
        let mut ui = TypedUi::new(reading, reading_view, Theme::dark());
        ui.set_measured(true);
        ui.set_viewport(VIEWPORT, 1.0);
        let mut shown = Shown {
            ui,
            scene: Scene::new(),
        };
        shown.render(now);
        shown
    }

    fn show(&mut self, step: &Step) {
        let value = step.text.clone();
        let counting = self.ui.state().counting.map(|_| step.counting);
        self.ui.update(|reading| {
            reading.value = value;
            reading.counting = counting;
        });
    }

    fn render(&mut self, now: Instant) {
        self.ui.request_frame();
        self.ui
            .render(Rendering::new(&mut self.scene).with_time(now));
    }

    fn size(&self) -> Size {
        self.ui.content_size()
    }
}

#[derive(Debug)]
struct Step {
    text: String,
    counting: Counting,
    frames: usize,
}

fn step(source: &mut Source, by_value: bool) -> Step {
    let number = source.int(0..=120_000u32);
    let text = match source.below(5) {
        0 => format!("{}:{:02}", number / 60 % 24, number % 60),
        1 => format!("{}%", number % 101),
        2 => format!("-{number}"),
        3 => format!("{}.{} °C", number / 10 % 50, number % 10),
        _ => number.to_string(),
    };
    let counting = match by_value {
        true => Counting::Value(f64::from(number)),
        false => Counting::Up,
    };
    Step {
        text,
        counting,
        frames: source.int(0..=20usize),
    }
}

fn steps(source: &mut Source) -> Vec<Step> {
    let by_value = source.bool();
    source.vec(1..=8, |source| step(source, by_value))
}

#[derive(State)]
struct Carried {
    value: String,
    by: f32,
}

struct Carrier {
    by: f32,
}

impl Widget for Carrier {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column().size(Length::FILL, Length::FILL)
    }

    fn children_offset(&self, _state: &(), _bounds: Rect, _content: Size) -> Point {
        Point::new(self.by, 0.0)
    }

    fn same(&self, other: &Self) -> bool {
        self.by == other.by
    }
}

fn carried_view(carried: &Carried) -> impl View {
    let clock = text(carried.value.clone())
        .label()
        .no_wrap()
        .odometer(Counting::Up);
    Element::with_children(Carrier { by: carried.by }, vec![clock.build()])
}

#[test]
fn odometer_rides_along_when_an_ancestor_moves() {
    let mut now = Instant::now();
    let carried = Carried {
        value: String::from("10:00:00"),
        by: 0.0,
    };
    let mut ui = TypedUi::new(carried, carried_view, Theme::dark());
    ui.set_measured(true);
    ui.set_viewport(VIEWPORT, 1.0);
    let mut scene = Scene::new();
    ui.render(Rendering::new(&mut scene).with_time(now));
    ui.update(|carried| carried.by = CARRIED);
    now += FRAME;
    ui.render(Rendering::new(&mut scene).with_time(now));
    ui.update(|carried| carried.value = String::from("10:00:01"));
    now += FRAME;
    ui.render(Rendering::new(&mut scene).with_time(now));
    assert!(ui.needs_render(), "the changed digit did not roll");
    now += ROLLED;
    ui.render(Rendering::new(&mut scene).with_time(now));
    now += FRAME;
    ui.render(Rendering::new(&mut scene).with_time(now));
    assert!(
        !ui.needs_render(),
        "unchanged digits glided by the distance their ancestor carried them"
    );
}

#[test]
fn odometer_lays_out_as_its_text_while_rolling_and_settles() {
    Property::new().cases(48).check(steps, |steps| {
        let mut now = Instant::now();
        let mut rolling = Shown::new("0", Some(Counting::Up), now);
        let mut plain = Shown::new("0", None, now);
        let mut last = String::from("0");
        for step in &steps {
            rolling.show(step);
            plain.show(step);
            let value = &step.text;
            for frame in 0..=step.frames {
                now += FRAME;
                rolling.render(now);
                plain.render(now);
                assert_eq!(rolling.size(), plain.size(), "{value} measured apart");
                if frame == 0 && *value != last {
                    assert!(rolling.ui.needs_render(), "{last} to {value} did not roll");
                }
            }
            last.clone_from(value);
        }
        now += SETTLE;
        rolling.render(now);
        now += FRAME;
        rolling.render(now);
        assert!(!rolling.ui.needs_render(), "{last} never settled");
    });
}
