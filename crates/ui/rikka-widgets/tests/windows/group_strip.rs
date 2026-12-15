use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::Size;
use rikka_ui::*;
use rikka_widgets::*;

const VIEW: Size = Size::new(480.0, 240.0);

const SETTLED: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
struct Live(String);

#[derive(State)]
struct Notes {
    open: Vec<String>,
    selected: usize,
    torn: Vec<String>,
    opened: usize,
    grouping: Grouping,
}

impl Notes {
    fn holding(names: &[&str], grouping: Grouping) -> Self {
        Self {
            open: names.iter().map(|name| (*name).to_owned()).collect(),
            selected: 0,
            torn: Vec::new(),
            opened: 0,
            grouping,
        }
    }

    fn select(&mut self, at: usize) {
        self.selected = at;
    }

    fn close(&mut self, at: usize) {
        self.open.remove(at);
    }

    fn open_new(&mut self) {
        self.opened += 1;
    }

    fn lift(&mut self, at: usize) -> Option<Live> {
        (at < self.open.len()).then(|| Live(self.open.remove(at)))
    }

    fn land(&mut self, at: usize, Live(name): Live) {
        self.open.insert(at.min(self.open.len()), name);
    }

    fn tear_off(&mut self, Live(name): Live) {
        self.torn.push(name);
    }
}

fn notes(notes: &Notes) -> impl View {
    let strip = tabs(notes.selected)
        .in_caption()
        .items(notes.open.iter().map(|name| tab(name.clone())))
        .on_select(Notes::select)
        .on_close(Notes::close)
        .on_new(Notes::open_new)
        .transfers(
            Transfer::group("rikka.test.notes")
                .take(Notes::lift)
                .insert(Notes::land)
                .tear_off(Notes::tear_off, false),
        );
    window_frame(container(text("body")).fill())
        .caption(strip.build())
        .chrome(WindowChrome::new("notes").grouping(notes.grouping))
}

fn shown(state: Notes) -> (TypedUi<Notes>, Scene) {
    let mut ui = TypedUi::new(state, notes, Theme::dark());
    let mut scene = Scene::new();
    ui.set_viewport(VIEW, 1.0);
    settle(&mut ui, &mut scene);
    (ui, scene)
}

fn settle(ui: &mut TypedUi<Notes>, scene: &mut Scene) {
    let now = Instant::now();
    ui.render(Rendering::new(scene).with_time(now));
    ui.render(Rendering::new(scene).with_time(now + SETTLED));
}

fn titles(offer: &GroupOffer) -> Vec<&str> {
    offer.tabs.iter().map(|tab| tab.title.as_str()).collect()
}

#[test]
fn a_tabbed_caption_strip_offers_its_tabs_and_well() {
    let (ui, _scene) = shown(Notes::holding(&["one", "two"], Grouping::Tab));
    let offer = ui.group_offer();
    assert_eq!(titles(offer), ["one", "two"]);
    assert_eq!(offer.selected, Some(0));
    let well = offer.well.expect("the strip offers its room");
    assert!(well.width() > 0.0 && well.height() > 0.0);
    assert!(offer.tabs.iter().all(|tab| tab.closable));
}

#[test]
fn outside_a_tab_the_caption_keeps_its_strip_and_offers_only_room_for_the_buttons() {
    let button_room = rikka_types::Rect::new(
        VIEW.width - rikka_theme::caption::BUTTON_ROW,
        0.0,
        rikka_theme::caption::BUTTON_ROW,
        rikka_theme::caption::HEIGHT,
    );
    let cases = [
        (Grouping::Alone, None),
        (
            Grouping::Pane {
                carries_buttons: false,
            },
            None,
        ),
        (
            Grouping::Pane {
                carries_buttons: true,
            },
            Some(button_room),
        ),
    ];
    for (grouping, well) in cases {
        let (ui, _scene) = shown(Notes::holding(&["one", "two"], grouping));
        let expected = GroupOffer {
            well,
            ..GroupOffer::default()
        };
        assert_eq!(ui.group_offer(), &expected, "{grouping:?}");
    }
}

#[test]
fn group_events_act_on_the_strip() {
    let (mut ui, mut scene) = shown(Notes::holding(&["one", "two", "three"], Grouping::Tab));
    let cases: [(GroupEvent, &[&str], usize); 3] = [
        (GroupEvent::Activate(2), &["one", "two", "three"], 2),
        (
            GroupEvent::Move { id: 0, index: 2 },
            &["two", "three", "one"],
            2,
        ),
        (GroupEvent::Close(1), &["two", "one"], 2),
    ];
    for (event, open, selected) in cases {
        ui.handle_event(Event::Group(event.clone()));
        settle(&mut ui, &mut scene);
        let names: Vec<&str> = ui.state().open.iter().map(String::as_str).collect();
        assert_eq!(names, open, "after {event:?}");
        assert_eq!(ui.state().selected, selected, "after {event:?}");
    }

    ui.handle_event(Event::Group(GroupEvent::NewTab));
    assert_eq!(ui.state().opened, 1);
}

#[test]
fn a_split_tab_tears_off_and_claims_the_next_window() {
    let (mut ui, mut scene) = shown(Notes::holding(&["one", "two"], Grouping::Tab));
    ui.handle_event(Event::Group(GroupEvent::Split {
        id: 1,
        token: "split-7".to_owned(),
    }));
    settle(&mut ui, &mut scene);
    assert_eq!(ui.state().torn, ["two"]);
    assert_eq!(ui.state().open, ["one"]);
    assert!(
        ui.take_window_requests()
            .contains(&WindowRequest::Claim("split-7".to_owned()))
    );
}
