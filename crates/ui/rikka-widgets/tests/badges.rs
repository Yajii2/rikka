use std::time::Instant;

use rikka_renderer::Scene;
use rikka_theme::Theme;
use rikka_types::Size;
use rikka_ui::*;
use rikka_widgets::*;

const VIEW: Size = Size::new(200.0, 200.0);
const AT: f32 = 50.0;
const BADGE_HEIGHT: f32 = 16.0;

struct Face {
    side: f32,
}

impl Widget for Face {
    type State = ();

    fn layout(&self) -> Layout {
        Layout::row().size(Length::px(self.side), Length::px(self.side))
    }
}

#[derive(State)]
struct Rail {
    side: f32,
}

fn rail_view(rail: &Rail) -> Element {
    container(badged(
        Element::new(Face { side: rail.side }),
        count_badge(3),
    ))
    .position(AT, AT)
    .build()
}

fn laid(dump: &str, name: &str) -> Option<(f32, f32, f32, f32)> {
    let line = dump
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with(&format!("{name} [")))?;
    let rect = line.split('[').nth(1)?.split(']').next()?;
    let mut parts = rect.split(' ');
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let (width, height) = parts.next()?.split_once('x')?;
    Some((x, y, width.parse().ok()?, height.parse().ok()?))
}

#[derive(State)]
struct Count {
    count: u32,
}

fn count_view(count: &Count) -> Element {
    container(count_badge(count.count)).position(AT, AT).build()
}

#[test]
fn count_badges_hug_their_digits() {
    for (count, round) in [(1, true), (7, true), (12, false), (100, false)] {
        let mut ui = TypedUi::new(Count { count }, count_view, Theme::dark());
        ui.set_viewport(VIEW, 1.0);
        ui.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
        let dump = ui.dump();
        let badge = laid(&dump, "Container").expect("the badge is laid out");
        let digits = laid(&dump, "Text").expect("the digits are laid out");
        assert_eq!(badge.3, BADGE_HEIGHT, "{count}: badge height");
        assert_eq!(
            badge.2 == BADGE_HEIGHT,
            round,
            "{count}: badge width {} in\n{dump}",
            badge.2
        );
        let (badge_middle, digits_middle) = (badge.0 + badge.2 / 2.0, digits.0 + digits.2 / 2.0);
        assert!(
            (badge_middle - digits_middle).abs() <= 0.5,
            "{count}: digits centred at {digits_middle}, badge at {badge_middle}\n{dump}"
        );
    }
}

#[test]
fn badges_sit_on_the_top_end_corner_of_any_size() {
    for side in [24.0, 36.0] {
        let mut ui = TypedUi::new(Rail { side }, rail_view, Theme::dark());
        ui.set_viewport(VIEW, 1.0);
        ui.render(Rendering::new(&mut Scene::new()).with_time(Instant::now()));
        let dump = ui.dump();
        let face = laid(&dump, "Face").expect("the face is laid out");
        let badge = dump
            .lines()
            .filter_map(|line| laid(line, "Container"))
            .find(|rect| rect.3 == BADGE_HEIGHT)
            .unwrap_or_else(|| panic!("{side}: no badge in\n{dump}"));
        let (badge_end, face_end) = (badge.0 + badge.2, face.0 + face.2);
        assert_eq!(face.0, AT, "{side}: the face keeps its place");
        assert!(
            badge_end > face_end && badge_end - face_end <= 6.0,
            "{side}: badge ends at {badge_end}, face at {face_end}"
        );
        assert!(
            badge.1 < face.1 && face.1 - badge.1 <= 6.0,
            "{side}: badge top {} against face top {}",
            badge.1,
            face.1
        );
    }
}
