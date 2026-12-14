use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Modifiers, Point, PointerButton, Size};
use rikka_ui::*;
use rikka_widgets::*;

const VIEW: Size = Size::new(420.0, 300.0);
const TILE: f32 = 80.0;
const GAP: f32 = 20.0;
const TILES: usize = 60;
const ACROSS: usize = 4;
const FRAME: Duration = Duration::from_millis(16);
const SETTLE_FRAMES: usize = 30;
const EDGE_FRAMES: usize = 40;
const IN_GAP: Point = Point::new(90.0, 90.0);

#[derive(State)]
struct Board {
    began: Vec<Modifiers>,
    covered: Vec<usize>,
}

fn board_view(_board: &Board) -> Element {
    lazy_tiles(Length::px(TILE), TILES, |_slot| {
        container(spacer())
            .width(Length::px(TILE))
            .height(Length::px(TILE))
    })
    .uniform(TILE)
    .gap(Space::from(GAP))
    .on_marquee(|board: &mut Board, change: MarqueeChange| match change {
        MarqueeChange::Began(modifiers) => {
            board.began.push(modifiers);
            board.covered.clear();
        }
        MarqueeChange::Covered(covered) => board.covered = covered,
    })
    .fill()
    .build()
}

struct Sweeper {
    ui: TypedUi<Board>,
    scene: Scene,
    now: Instant,
}

impl Sweeper {
    fn new() -> Self {
        let board = Board {
            began: Vec::new(),
            covered: Vec::new(),
        };
        let mut ui = TypedUi::new(board, board_view, Theme::dark());
        ui.set_viewport(VIEW, 1.0);
        let mut sweeper = Self {
            ui,
            scene: Scene::new(),
            now: Instant::now(),
        };
        sweeper.frames(SETTLE_FRAMES);
        sweeper
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.now += FRAME;
            self.ui.request_frame();
            self.ui
                .render(Rendering::new(&mut self.scene).with_time(self.now));
        }
    }

    fn send(&mut self, event: Event) {
        self.ui.handle_event(event);
        self.frames(1);
    }

    fn press(&mut self, at: Point, modifiers: Modifiers) {
        self.send(Event::PointerMoved(at));
        self.send(Event::PointerPressed {
            position: at,
            button: PointerButton::Primary,
            modifiers,
        });
    }

    fn release(&mut self, at: Point) {
        self.send(Event::PointerReleased {
            position: at,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        });
    }

    fn covered(&self) -> Vec<usize> {
        let mut covered = self.ui.state().covered.clone();
        covered.sort_unstable();
        covered
    }
}

fn tile(row: usize, column: usize) -> usize {
    row * ACROSS + column
}

#[test]
fn dragging_from_empty_space_covers_every_cell_the_marquee_crosses() {
    let mut sweeper = Sweeper::new();
    sweeper.press(IN_GAP, Modifiers::CONTROL);
    assert_eq!(sweeper.ui.state().began, [Modifiers::CONTROL]);
    assert!(sweeper.covered().is_empty(), "a press covers nothing");

    sweeper.send(Event::PointerMoved(Point::new(250.0, 250.0)));
    assert_eq!(
        sweeper.covered(),
        [tile(1, 1), tile(1, 2), tile(2, 1), tile(2, 2)]
    );

    sweeper.send(Event::PointerMoved(Point::new(10.0, 10.0)));
    assert_eq!(
        sweeper.covered(),
        [tile(0, 0)],
        "the marquee turns at its anchor"
    );

    sweeper.release(Point::new(10.0, 10.0));
    sweeper.send(Event::PointerMoved(Point::new(350.0, 250.0)));
    assert_eq!(sweeper.covered(), [tile(0, 0)], "release ends the sweep");
}

#[test]
fn holding_the_pointer_at_the_edge_scrolls_and_keeps_covering() {
    let mut sweeper = Sweeper::new();
    sweeper.press(IN_GAP, Modifiers::NONE);
    sweeper.send(Event::PointerMoved(Point::new(150.0, VIEW.height - 2.0)));
    let before = sweeper.covered();
    assert_eq!(before, [tile(1, 1), tile(2, 1)]);

    sweeper.frames(EDGE_FRAMES);
    let after = sweeper.covered();
    assert!(
        after.contains(&tile(1, 1)),
        "the marquee stays anchored where it began: {after:?}"
    );
    assert!(
        after.iter().any(|&index| index >= tile(4, 0)),
        "scrolling at the edge reaches rows below the view: {after:?}"
    );
    assert!(
        after.iter().all(|&index| index % ACROSS == 1),
        "only the swept column is covered: {after:?}"
    );
}
