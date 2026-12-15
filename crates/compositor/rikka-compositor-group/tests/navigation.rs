use rikka_compositor_geometry::Direction;
use rikka_compositor_group::{Group, Place, Step};

fn three_tabs() -> Group<u32> {
    let mut group = Group::new(1, 2, Place::Tab { into: 1, index: 1 }).expect("new group");
    group
        .join(3, Place::Tab { into: 1, index: 2 })
        .expect("join");
    group
}

#[test]
fn stepping_wraps_around_the_focused_stack() {
    let mut group = three_tabs();
    group.activate(1);
    assert_eq!(group.step(Step::Next), Some(2));
    assert_eq!(group.step(Step::Previous), Some(3));
    group.activate(3);
    assert_eq!(group.step(Step::Next), Some(1));
}

#[test]
fn a_lone_pane_has_no_step() {
    let group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Down,
        },
    )
    .expect("dock");
    assert_eq!(group.step(Step::Next), None);
}

#[test]
fn activating_shows_the_member_and_reports_changes() {
    let mut group = three_tabs();
    assert!(group.activate(1));
    assert!(!group.activate(1));
    assert_eq!(group.shown(), vec![1]);
    assert_eq!(group.focus(), 1);
}

#[test]
fn reordering_keeps_the_shown_tab() {
    let mut group = three_tabs();
    group.activate(2);
    assert!(group.reorder(3, 0));
    assert_eq!(group.tabs_of(1), Some(&[3, 1, 2][..]));
    assert_eq!(group.shown(), vec![2]);
    assert!(!group.reorder(3, 0));
}
