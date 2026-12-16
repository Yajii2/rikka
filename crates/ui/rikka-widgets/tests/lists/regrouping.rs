use std::time::{Duration, Instant};

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::Size;
use rikka_ui::*;
use rikka_widgets::*;

const ROOM: Size = Size::new(1200.0, 800.0);
const FRAME: Duration = Duration::from_millis(16);
const SETTLE_FRAMES: usize = 60;
const TILES: usize = 30;
const GAP: f32 = 16.0;
const CAPTION: f32 = 110.0;
const SIDEBARS: [f32; 2] = [240.0, 76.0];
const LEAST_TILE: f32 = 300.0;

struct Tile {
    width: f32,
}

impl Widget for Tile {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(
            Length::px(self.width),
            Length::px(self.width * 9.0 / 16.0 + CAPTION),
        )
    }
}

#[derive(State)]
struct Feed {
    sidebar: Tracked<f32>,
}

fn columns(sidebar: f32) -> usize {
    (((ROOM.width - sidebar + GAP) / (LEAST_TILE + GAP)).floor() as usize).max(1)
}

fn tile_width(sidebar: f32) -> f32 {
    let columns = columns(sidebar) as f32;
    (ROOM.width - sidebar - GAP * (columns - 1.0)) / columns
}

fn feed_view(feed: &Feed) -> Element {
    let sidebar = *feed.sidebar;
    let columns = columns(sidebar);
    let width = tile_width(sidebar);
    let list = lazy_column(TILES.div_ceil(columns), move |slot| {
        let tiles = (slot.index * columns..((slot.index + 1) * columns).min(TILES))
            .map(|_| Element::new(Tile { width }))
            .collect::<Vec<_>>();
        row_of(tiles).gap(GAP).fill_width()
    })
    .estimate(Length::px(width * 9.0 / 16.0 + CAPTION))
    .gap(GAP)
    .grow(1.0)
    .fill_height();
    row_of([Element::new(Tile { width: sidebar }), list.build()])
        .fill()
        .build()
}

fn settle(ui: &mut TypedUi<Feed>, scene: &mut Scene, now: &mut Instant) {
    for _ in 0..SETTLE_FRAMES {
        *now += FRAME;
        ui.render(Rendering::new(scene).with_time(*now));
    }
}

fn shown_tiles(dump: &str) -> Vec<(f32, f32)> {
    dump.lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("Tile [") && !line.ends_with("culled"))
        .filter_map(|line| {
            let rect = line.strip_prefix("Tile [")?.split(']').next()?;
            let mut parts = rect.split(' ');
            let _x = parts.next()?;
            let y: f32 = parts.next()?.parse().ok()?;
            let (_, height) = parts.next()?.split_once('x')?;
            Some((y, height.parse().ok()?))
        })
        .filter(|(y, height)| *y < ROOM.height && y + height > 0.0)
        .collect()
}

#[test]
fn regrouped_bands_still_fill_the_view() {
    let mut ui = TypedUi::new(
        Feed {
            sidebar: Tracked::new(SIDEBARS[0]),
        },
        feed_view,
        Theme::dark(),
    );
    ui.set_viewport(ROOM, 1.0);
    let (mut scene, mut now) = (Scene::new(), Instant::now());
    settle(&mut ui, &mut scene, &mut now);
    for sidebar in [SIDEBARS[0], SIDEBARS[1], SIDEBARS[0], SIDEBARS[1]] {
        ui.update(|feed| feed.sidebar.set(sidebar));
        settle(&mut ui, &mut scene, &mut now);
        let columns = columns(sidebar);
        let pitch = tile_width(sidebar) * 9.0 / 16.0 + CAPTION + GAP;
        let wanted = ((ROOM.height / pitch).ceil() as usize * columns).min(TILES);
        let shown = shown_tiles(&ui.dump());
        assert!(
            shown.len() > wanted,
            "{columns} columns show {} tiles at {shown:?}, want {wanted}",
            shown.len()
        );
    }
}
