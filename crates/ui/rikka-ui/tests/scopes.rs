use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::{Modifiers, Point, PointerButton, Size};
use rikka_ui::*;

const VIEW: Size = Size::new(200.0, 100.0);
const ROW: f32 = 40.0;
const FETCHED: u32 = 7;
const TICK: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PaneId(u32);

#[derive(State)]
struct Pane {
    id: PaneId,
    seen: Vec<Option<PaneId>>,
    loaded: Vec<u32>,
}

#[derive(State)]
struct Desk {
    #[untracked]
    panes: Vec<Pane>,
}

impl Desk {
    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|pane| pane.id == id)
    }

    fn pane(&self, id: PaneId) -> &Pane {
        self.panes
            .iter()
            .find(|pane| pane.id == id)
            .expect("pane exists")
    }
}

impl Pane {
    fn new(id: u32) -> Pane {
        Pane {
            id: PaneId(id),
            seen: Vec::new(),
            loaded: Vec::new(),
        }
    }

    fn pressed(&mut self) {
        self.seen.push(scope_key::<PaneId>());
        let value = self.id.0;
        spawn_keyed("load", async move { value }, Pane::landed);
    }

    fn landed(&mut self, value: u32) {
        self.loaded.push(value);
    }
}

struct Presser {
    on_press: Action<()>,
    on_fetched: Action<(u32,)>,
}

impl Widget for Presser {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(Length::px(VIEW.width), Length::px(ROW))
    }

    fn event(&self, (): &mut (), event: &Event, ctx: &mut EventCtx<'_>) {
        match event {
            Event::PointerPressed {
                button: PointerButton::Secondary,
                ..
            } => {
                if let Some(fetched) = self.on_fetched.handler() {
                    spawn(async { FETCHED }, fetched.clone());
                }
            }
            Event::PointerPressed { .. } => ctx.act(&self.on_press, ()),
            _ => {}
        }
    }
}

struct Column;

impl Widget for Column {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::column().size(Length::px(VIEW.width), Length::px(VIEW.height))
    }
}

fn desk(desk: &Desk) -> Element {
    let rows = desk
        .panes
        .iter()
        .map(|pane| {
            scope_keyed(
                pane.id,
                Desk::pane_mut,
                Element::new(Presser {
                    on_press: Action::new(Pane::pressed),
                    on_fetched: Action::new(Pane::landed),
                }),
            )
        })
        .collect();
    Element::with_children(Column, rows)
}

fn ui(panes: Vec<Pane>) -> TypedUi<Desk> {
    let mut ui = TypedUi::new(Desk { panes }, desk, Theme::dark());
    ui.set_viewport(VIEW, 1.0);
    ui.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
    ui
}

fn press(ui: &mut TypedUi<Desk>, row: usize) {
    press_with(ui, row, PointerButton::Primary);
}

fn press_with(ui: &mut TypedUi<Desk>, row: usize, button: PointerButton) {
    let position = Point::new(10.0, ROW * row as f32 + ROW / 2.0);
    let modifiers = Modifiers::NONE;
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

fn press_relaying(ui: &mut TypedUi<Desk>) {
    ui.start(|_: &mut Desk| {
        act_keyed(PaneId(1), Desk::pane_mut, |_: &mut Pane| {
            act_keyed(PaneId(2), Desk::pane_mut, Pane::pressed);
            act_unscoped(|desk: &mut Desk| {
                let seen = scope_key::<PaneId>();
                if let Some(pane) = desk.pane_mut(PaneId(1)) {
                    pane.seen.push(seen);
                }
            });
        });
    });
}

fn started(jobs: &[Job]) -> Vec<(u64, Option<u64>)> {
    jobs.iter()
        .filter_map(|job| match job {
            Job::Start { id, key, .. } => Some((*id, *key)),
            Job::Cancel(_) | Job::Stop(_) => None,
        })
        .collect()
}

#[test]
fn keyed_scope_reaches_its_own_state() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    press(&mut ui, 1);
    assert!(ui.state().pane(PaneId(1)).seen.is_empty());
    assert_eq!(ui.state().pane(PaneId(2)).seen, [Some(PaneId(2))]);
}

#[test]
fn keyed_jobs_are_separate_per_scope() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    press(&mut ui, 0);
    press(&mut ui, 1);
    let jobs = started(&ui.take_jobs());
    assert_eq!(jobs.len(), 2);
    assert_ne!(jobs[0].1, jobs[1].1);
    for (id, value) in [(jobs[0].0, 1_u32), (jobs[1].0, 2)] {
        ui.complete_job(JobResult {
            job: id,
            output: Some(Box::new(value)),
        });
    }
    assert_eq!(ui.state().pane(PaneId(1)).loaded, [1]);
    assert_eq!(ui.state().pane(PaneId(2)).loaded, [2]);
}

#[test]
fn jobs_a_widget_starts_itself_land_in_its_scope() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    press_with(&mut ui, 1, PointerButton::Secondary);
    let jobs = started(&ui.take_jobs());
    ui.complete_job(JobResult {
        job: jobs[0].0,
        output: Some(Box::new(FETCHED)),
    });
    assert_eq!(ui.state().pane(PaneId(2)).loaded, [FETCHED]);
    assert!(ui.state().pane(PaneId(1)).loaded.is_empty());
}

#[test]
fn acting_into_a_keyed_scope_keeps_its_landings_there() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    ui.start(|_: &mut Desk| {
        act_keyed(PaneId(2), Desk::pane_mut, Pane::pressed);
    });
    assert_eq!(ui.state().pane(PaneId(2)).seen, [Some(PaneId(2))]);
    let jobs = started(&ui.take_jobs());
    ui.complete_job(JobResult {
        job: jobs[0].0,
        output: Some(Box::new(2_u32)),
    });
    assert_eq!(ui.state().pane(PaneId(2)).loaded, [2]);
    assert!(ui.state().pane(PaneId(1)).loaded.is_empty());
}

#[test]
fn acting_from_one_keyed_scope_into_another_reroots() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    ui.update(|desk| desk.panes[0].seen.clear());
    press_relaying(&mut ui);
    assert_eq!(ui.state().pane(PaneId(2)).seen, [Some(PaneId(2))]);
    assert_eq!(ui.state().pane(PaneId(1)).seen, [None]);
}

#[test]
fn unscoped_jobs_outlive_their_scope() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    ui.start(|_: &mut Desk| {
        act_keyed(PaneId(1), Desk::pane_mut, |_: &mut Pane| {
            unscoped(|| {
                spawn_keyed("load", async { 9_u32 }, |desk: &mut Desk, value: u32| {
                    if let Some(pane) = desk.pane_mut(PaneId(2)) {
                        pane.loaded.push(value);
                    }
                });
            });
        });
    });
    let jobs = started(&ui.take_jobs());
    assert_eq!(jobs[0].1, Some(hash_of("load")));
    ui.update(|desk| desk.panes.retain(|pane| pane.id != PaneId(1)));
    ui.complete_job(JobResult {
        job: jobs[0].0,
        output: Some(Box::new(9_u32)),
    });
    assert_eq!(ui.state().pane(PaneId(2)).loaded, [9]);
}

#[test]
fn landing_after_scope_is_gone_is_dropped() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    press(&mut ui, 0);
    let jobs = started(&ui.take_jobs());
    ui.update(|desk| desk.panes.retain(|pane| pane.id != PaneId(1)));
    ui.complete_job(JobResult {
        job: jobs[0].0,
        output: Some(Box::new(1_u32)),
    });
    assert!(ui.state().pane(PaneId(2)).loaded.is_empty());
}

#[test]
fn lasting_jobs_of_a_gone_scope_are_stopped() {
    let mut ui = ui(vec![Pane::new(1), Pane::new(2)]);
    ui.start(|_: &mut Desk| {
        act_keyed(PaneId(1), Desk::pane_mut, |_: &mut Pane| {
            every_keyed("tick", TICK, |pane: &mut Pane| pane.loaded.push(0));
        });
    });
    let jobs = started(&ui.take_jobs());
    ui.update(|desk| desk.panes.retain(|pane| pane.id != PaneId(1)));
    ui.complete_job(JobResult {
        job: jobs[0].0,
        output: Some(Box::new(())),
    });
    let stopped = ui
        .take_jobs()
        .iter()
        .any(|job| matches!(job, Job::Stop(id) if *id == jobs[0].0));
    assert!(stopped);
}
