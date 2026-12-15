use rikka_compositor_geometry::{Direction, Point};
use rikka_compositor_group::{Aim, Guide, landing};

use crate::rect;

#[test]
fn the_guide_aims_at_the_target_under_the_point() {
    let guide = Guide::over(rect(0, 0, 800, 600));
    let cases = [
        (Point::new(400.0, 300.0), Some(Aim::Tab)),
        (Point::new(348.0, 300.0), Some(Aim::Side(Direction::Left))),
        (Point::new(452.0, 300.0), Some(Aim::Side(Direction::Right))),
        (Point::new(400.0, 248.0), Some(Aim::Side(Direction::Up))),
        (Point::new(400.0, 352.0), Some(Aim::Side(Direction::Down))),
        (Point::new(100.0, 100.0), None),
    ];
    for (point, aim) in cases {
        assert_eq!(guide.aim_at(point), aim, "at {point:?}");
    }
}

#[test]
fn landing_previews_half_the_pane_or_all_of_it() {
    let pane = rect(100, 50, 801, 600);
    let cases = [
        (Aim::Tab, pane),
        (Aim::Side(Direction::Left), rect(100, 50, 400, 600)),
        (Aim::Side(Direction::Right), rect(501, 50, 400, 600)),
        (Aim::Side(Direction::Up), rect(100, 50, 801, 300)),
        (Aim::Side(Direction::Down), rect(100, 350, 801, 300)),
    ];
    for (aim, landed) in cases {
        assert_eq!(landing(pane, aim), landed, "{aim:?}");
    }
}
