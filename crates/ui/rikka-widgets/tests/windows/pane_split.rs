use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Point, Rect, Size};
use rikka_ui::*;
use rikka_widgets::{column, *};

const VIEW: Size = Size::new(480.0, 200.0);

const SETTLED: Duration = Duration::from_secs(2);

const GROUP: &str = "rikka.test.tab";

struct Carried;

const RIM: f32 = 1.0;

const STRIP: f32 = 30.0;

const LEAST_FIRST: f32 = 200.0;

type Watch = Rc<Cell<Rect>>;

struct Body {
    at: Watch,
}

impl Widget for Body {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column().grow(1.0)
    }

    fn paint(&self, _state: &mut (), ctx: &mut PaintCtx<'_>) {
        self.at.set(ctx.bounds());
    }
}

#[derive(State)]
struct Window {
    divided: bool,
    ratio: f32,
    least: f32,
    landings: Vec<(u8, DropTarget)>,
    shown: [Watch; 2],
}

impl Window {
    fn whole() -> Self {
        Self {
            divided: false,
            ratio: 0.5,
            least: 0.0,
            landings: Vec::new(),
            shown: [Watch::default(), Watch::default()],
        }
    }

    fn pane_of(&self, which: u8) -> Element {
        let body = Element::new(Body {
            at: self.shown[usize::from(which)].clone(),
        });
        pane(
            container(
                column! {
                    spacer().height(Length::px(STRIP)).shrink(0.0);
                    body
                }
                .fill(),
            )
            .padding(Inset::all(RIM))
            .grow(1.0),
        )
        .accepting(
            GROUP,
            move |window: &mut Window, landing: DropTarget, Carried| {
                window.landings.push((which, landing))
            },
        )
        .build()
    }
}

fn windowed(window: &Window) -> impl View {
    if !window.divided {
        return window.pane_of(0);
    }
    split(
        Axis::Horizontal,
        window.ratio,
        window.pane_of(0),
        window.pane_of(1),
    )
    .min_first(window.least)
    .on_resize(|window: &mut Window, ratio: f32| window.ratio = ratio)
    .build()
}

fn window(state: Window) -> (TypedUi<Window>, Scene) {
    let mut ui = TypedUi::new(state, windowed, Theme::dark());
    let mut scene = Scene::new();
    ui.set_viewport(VIEW, 1.0);
    settle(&mut ui, &mut scene);
    (ui, scene)
}

fn settle(ui: &mut TypedUi<Window>, scene: &mut Scene) {
    let now = Instant::now();
    ui.render(Rendering::new(scene).with_time(now));
    ui.render(Rendering::new(scene).with_time(now + SETTLED));
}

fn mime() -> String {
    format!(
        "application/x-rikka-tab;group={GROUP};pid={}",
        std::process::id()
    )
}

fn hover(ui: &mut TypedUi<Window>, scene: &mut Scene, at: Point, mime: &str) -> Option<String> {
    ui.handle_event(Event::DragMoved {
        position: at,
        offer: DragOffer::new([mime.to_owned()]),
    });
    settle(ui, scene);
    ui.drag_accepts().map(|accept| accept.mime.clone())
}

fn drag(ui: &mut TypedUi<Window>, scene: &mut Scene, from: Point, to: Point) {
    ui.handle_event(Event::PointerMoved(from));
    ui.handle_event(Event::PointerPressed {
        position: from,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    });
    settle(ui, scene);
    ui.handle_event(Event::PointerMoved(to));
    settle(ui, scene);
    ui.handle_event(Event::PointerReleased {
        position: to,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    });
    settle(ui, scene);
}

fn drop_at(ui: &mut TypedUi<Window>, scene: &mut Scene, at: Point) {
    let mime = mime();
    hover(ui, scene, at, &mime);
    set_drag_payload(Carried);
    ui.handle_event(Event::DragDropped {
        position: at,
        offer: DragOffer::new([mime]),
        action: DragAction::Move,
    });
    settle(ui, scene);
}

#[test]
fn split_holds_first_pane_minimum_and_gutter_at_its_edge() {
    let (mut ui, mut scene) = window(Window {
        divided: true,
        ratio: (LEAST_FIRST - 3.0) / (VIEW.width - SPLIT_GUTTER),
        least: LEAST_FIRST,
        ..Window::whole()
    });
    let edges = |ui: &TypedUi<Window>| {
        let [first, second] = &ui.state().shown;
        (
            first.get().max_x(),
            second.get().min_x(),
            second.get().max_x(),
        )
    };
    let held = (
        LEAST_FIRST - RIM,
        LEAST_FIRST + SPLIT_GUTTER + RIM,
        VIEW.width - RIM,
    );
    assert_eq!(edges(&ui), held);

    let gutter = Point::new(LEAST_FIRST + SPLIT_GUTTER / 2.0, 100.0);
    drag(&mut ui, &mut scene, gutter, Point::new(20.0, 100.0));

    let room = VIEW.width - SPLIT_GUTTER;
    assert!((ui.state().ratio * room - LEAST_FIRST).abs() < 0.5);
    assert_eq!(edges(&ui), held);

    drag(&mut ui, &mut scene, gutter, Point::new(303.0, 100.0));
    assert!((ui.state().ratio * room - 300.0).abs() < 0.5);
    assert_eq!(
        edges(&ui),
        (300.0 - RIM, 300.0 + SPLIT_GUTTER + RIM, VIEW.width - RIM)
    );
}

#[test]
fn tab_dropped_on_pane_edge_splits_pane() {
    let (mut ui, mut scene) = window(Window::whole());

    drop_at(&mut ui, &mut scene, Point::new(6.0, 100.0));
    drop_at(&mut ui, &mut scene, Point::new(474.0, 100.0));
    drop_at(&mut ui, &mut scene, Point::new(240.0, 6.0));
    drop_at(&mut ui, &mut scene, Point::new(240.0, 194.0));

    assert_eq!(
        ui.state().landings,
        [
            (0, DropTarget::Split(Side::Left)),
            (0, DropTarget::Split(Side::Right)),
            (0, DropTarget::Split(Side::Top)),
            (0, DropTarget::Split(Side::Bottom)),
        ]
    );
}
