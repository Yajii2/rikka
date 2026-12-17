use std::rc::Rc;
use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Modifiers, Point, ScrollDelta, Size};
use rikka_ui::*;
use rikka_widgets::*;

const ROOM: Size = Size::new(400.0, 600.0);
const FRAME: Duration = Duration::from_millis(16);
const SETTLE_FRAMES: usize = 90;
const SPINNER: u64 = 1_000_000;
const DAY: u64 = 1_000_001;
const OLDER: u64 = 2_000_000;
const PAGE: u64 = 50;
const STILL: f32 = 0.5;

struct Row {
    height: f32,
}

impl Widget for Row {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(Length::FILL, Length::px(self.height))
    }
}

fn height_of(name: u64) -> f32 {
    match name {
        SPINNER => 48.0,
        DAY => 32.0,
        name => 30.0 + (name * 37 % 80) as f32,
    }
}

#[derive(State)]
struct History {
    names: Tracked<Rc<[u64]>>,
    approached: Tracked<usize>,
    #[untracked]
    gravity: Gravity,
    #[untracked]
    place: Place,
}

fn history_view(history: &History) -> Element {
    let names = Rc::clone(&history.names);
    let named = Rc::clone(&history.names);
    lazy_column(names.len(), move |slot| {
        Element::new(Row {
            height: height_of(names[slot.index]),
        })
    })
    .named(move |index| named[index])
    .estimate(Length::px(60.0))
    .gravity(history.gravity)
    .place(&history.place)
    .on_approach_start(|history: &mut History| *history.approached += 1)
    .fill()
    .build()
}

struct Channel {
    ui: TypedUi<History>,
    scene: Scene,
    now: Instant,
}

impl Channel {
    fn open(gravity: Gravity) -> Channel {
        let mut names = vec![SPINNER, DAY];
        names.extend(0..PAGE);
        let history = History {
            names: Tracked::new(names.into()),
            approached: Tracked::new(0),
            gravity,
            place: Place::new(),
        };
        let mut ui = TypedUi::new(history, history_view, Theme::dark());
        ui.set_viewport(ROOM, 1.0);
        let mut channel = Channel {
            ui,
            scene: Scene::new(),
            now: Instant::now(),
        };
        channel.settle();
        channel
    }

    fn settle(&mut self) {
        for _ in 0..SETTLE_FRAMES {
            self.now += FRAME;
            self.ui
                .render(Rendering::new(&mut self.scene).with_time(self.now));
        }
    }

    fn scroll(&mut self, by: f32) {
        self.ui.handle_event(Event::Scroll {
            source: ScrollSource::Wheel,
            position: Point::new(ROOM.width / 2.0, ROOM.height / 2.0),
            delta: ScrollDelta::from_offset(Point::new(0.0, by)),
            modifiers: Modifiers::NONE,
        });
        self.settle();
    }

    fn load_older(&mut self, page: u64) {
        self.ui.update(|history| {
            let mut names = history.names.to_vec();
            let older = OLDER + page * PAGE;
            names.splice(2..2, older..older + PAGE);
            history.names.set(names.into());
        });
        self.settle();
    }

    fn top_of(&self, name: u64) -> f32 {
        let history = self.ui.state();
        let (band, within) = history
            .place
            .get()
            .row
            .expect("a measuring list publishes its row");
        let at = history
            .names
            .iter()
            .position(|named| *named == name)
            .expect("named row");
        let above: f32 = match at >= band {
            true => history.names[band..at].iter().copied().map(height_of).sum(),
            false => -history.names[at..band]
                .iter()
                .copied()
                .map(height_of)
                .sum::<f32>(),
        };
        above - within
    }

    fn approached(&self) -> usize {
        *self.ui.state().approached
    }
}

#[test]
fn history_loaded_at_the_very_top_leaves_the_read_rows_in_place() {
    let mut channel = Channel::open(Gravity::End);
    assert_eq!(channel.ui.state().place.get().offset, 0.0);
    assert_eq!(
        channel.approached(),
        1,
        "opening at the top asks for history"
    );
    let read = [0, 3, 6].map(|name| (name, channel.top_of(name)));

    channel.load_older(0);
    for (name, was) in read {
        let now = channel.top_of(name);
        assert!(
            (now - was).abs() < STILL,
            "row {name} moved from {was} to {now} when history arrived above"
        );
    }
    assert!(
        channel.top_of(SPINNER) < -ROOM.height,
        "the spinner stayed in view at {}",
        channel.top_of(SPINNER)
    );
    assert_eq!(
        channel.approached(),
        1,
        "asked for more history while far from the start"
    );

    for _ in 0..20 {
        channel.scroll(-400.0);
    }
    assert_eq!(
        channel.approached(),
        2,
        "scrolling back up asks for history again"
    );
    let read = channel.top_of(OLDER + 10);
    channel.load_older(1);
    let now = channel.top_of(OLDER + 10);
    assert!(
        (now - read).abs() < STILL,
        "row moved from {read} to {now} when the second page arrived"
    );
}

#[test]
fn a_feed_at_its_top_shows_rows_arriving_above() {
    let mut channel = Channel::open(Gravity::Start);
    channel.load_older(0);
    assert_eq!(channel.ui.state().place.get().offset, 0.0);
    assert_eq!(channel.top_of(SPINNER), 0.0);
}
