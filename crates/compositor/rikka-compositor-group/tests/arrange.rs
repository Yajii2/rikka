use rikka_compositor_geometry::{Direction, Logical, Point, Size};
use rikka_compositor_group::{Group, Place};

use crate::{no_minimum, rect};

fn side_by_side() -> Group<u32> {
    Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Right,
        },
    )
    .expect("dock")
}

#[test]
fn panes_tile_the_outer_rect_exactly() {
    let mut group = side_by_side();
    group
        .join(
            3,
            Place::Beside {
                pane: 2,
                side: Direction::Down,
            },
        )
        .expect("join");
    group
        .join(
            4,
            Place::Beside {
                pane: 1,
                side: Direction::Up,
            },
        )
        .expect("join");
    let outer = rect(10, 20, 1001, 767);
    let arranged = group.arrange(outer, no_minimum);
    let area: i32 = arranged
        .panes
        .iter()
        .map(|pane| pane.rect.size.w * pane.rect.size.h)
        .sum();
    assert_eq!(area, outer.size.w * outer.size.h);
    for (index, pane) in arranged.panes.iter().enumerate() {
        assert!(outer.contains_rect(pane.rect), "{pane:?}");
        for other in &arranged.panes[index + 1..] {
            assert!(!pane.rect.overlaps(other.rect), "{pane:?} {other:?}");
        }
    }
}

#[test]
fn minimum_sizes_add_along_the_split_and_widen_across_it() {
    let mut group = side_by_side();
    group
        .join(3, Place::Tab { into: 2, index: 1 })
        .expect("join");
    let minimum = |member: u32| -> Size<i32, Logical> {
        match member {
            1 => Size::new(300, 100),
            2 => Size::new(200, 400),
            _ => Size::new(250, 150),
        }
    };
    assert_eq!(group.minimum(minimum), Size::new(550, 400));
}

#[test]
fn a_shrunk_group_keeps_each_pane_at_its_minimum() {
    let group = side_by_side();
    let minimum = |member: u32| -> Size<i32, Logical> {
        match member {
            1 => Size::new(700, 0),
            _ => Size::new(0, 0),
        }
    };
    let arranged = group.arrange(rect(0, 0, 1000, 500), minimum);
    assert_eq!(arranged.panes[0].rect.size.w, 700);
    assert_eq!(arranged.panes[1].rect.size.w, 300);
}

#[test]
fn dragging_a_divider_moves_the_seam_within_the_minima() {
    let mut group = side_by_side();
    let outer = rect(0, 0, 1000, 500);
    let minimum = |_: u32| -> Size<i32, Logical> { Size::new(200, 0) };
    let divider = group
        .arrange(outer, minimum)
        .divider_at(Point::new(503.0, 250.0), 6.0)
        .expect("divider near the seam")
        .id
        .clone();
    for (to, seam) in [(650.0, 650), (950.0, 800), (40.0, 200)] {
        group.drag(outer, &divider, to, minimum);
        let arranged = group.arrange(outer, minimum);
        assert_eq!(arranged.panes[1].rect.loc.x, seam, "dragged to {to}");
    }
}

#[test]
fn dividers_are_found_only_within_reach() {
    let group = side_by_side();
    let arranged = group.arrange(rect(0, 0, 1000, 500), no_minimum);
    assert!(arranged.divider_at(Point::new(500.0, 10.0), 4.0).is_some());
    assert!(arranged.divider_at(Point::new(510.0, 10.0), 4.0).is_none());
    assert!(arranged.divider_at(Point::new(500.0, 900.0), 4.0).is_none());
}
