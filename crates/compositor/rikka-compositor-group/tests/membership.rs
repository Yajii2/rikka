use rikka_compositor_geometry::Direction;
use rikka_compositor_group::{Group, Place, Refusal, Remains};

use crate::{no_minimum, rect};

fn tabbed(host: u32, guest: u32) -> Group<u32> {
    Group::new(
        host,
        guest,
        Place::Tab {
            into: host,
            index: 1,
        },
    )
    .expect("new group")
}

#[test]
fn a_tab_joins_at_its_index_and_takes_focus() {
    let mut group = tabbed(1, 2);
    group
        .join(3, Place::Tab { into: 1, index: 0 })
        .expect("join");
    assert_eq!(group.tabs_of(2), Some(&[3, 1, 2][..]));
    assert_eq!(group.focus(), 3);
    assert_eq!(group.shown(), vec![3]);
    assert!(!group.is_shown(1));
}

#[test]
fn joining_refuses_members_and_strangers() {
    let mut group = tabbed(1, 2);
    assert_eq!(
        group.join(2, Place::Tab { into: 1, index: 0 }),
        Err(Refusal::Member)
    );
    assert_eq!(
        group.join(4, Place::Tab { into: 9, index: 0 }),
        Err(Refusal::Stranger)
    );
    assert_eq!(
        Group::new(1, 2, Place::Tab { into: 2, index: 0 }),
        Err(Refusal::Stranger)
    );
}

#[test]
fn docking_splits_the_pane_on_the_aimed_side() {
    let group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Left,
        },
    )
    .expect("dock");
    let arranged = group.arrange(rect(0, 0, 1000, 600), no_minimum);
    let panes: Vec<_> = arranged
        .panes
        .iter()
        .map(|pane| (pane.shown, pane.rect))
        .collect();
    assert_eq!(
        panes,
        vec![(2, rect(0, 0, 500, 600)), (1, rect(500, 0, 500, 600))]
    );
    assert_eq!(group.shown(), vec![2, 1]);
}

#[test]
fn docking_along_the_same_axis_adds_a_sibling() {
    let mut group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Right,
        },
    )
    .expect("dock");
    group
        .join(
            3,
            Place::Beside {
                pane: 2,
                side: Direction::Right,
            },
        )
        .expect("join");
    let arranged = group.arrange(rect(0, 0, 1000, 400), no_minimum);
    let widths: Vec<i32> = arranged.panes.iter().map(|pane| pane.rect.size.w).collect();
    assert_eq!(widths, vec![500, 250, 250]);
    assert_eq!(arranged.dividers.len(), 2);
}

#[test]
fn leaving_folds_empty_panes_and_single_splits() {
    let mut group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Right,
        },
    )
    .expect("dock");
    group
        .join(
            3,
            Place::Beside {
                pane: 2,
                side: Direction::Down,
            },
        )
        .expect("join");
    let Remains::Group(group) = group.without(3) else {
        panic!("two members remain");
    };
    let arranged = group.arrange(rect(0, 0, 1000, 400), no_minimum);
    assert_eq!(arranged.panes.len(), 2);
    assert_eq!(arranged.panes[1].rect, rect(500, 0, 500, 400));
    assert_eq!(group.without(1), Remains::Alone(2));
}

#[test]
fn leaving_hands_focus_to_the_neighbouring_tab() {
    let mut group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Right,
        },
    )
    .expect("dock");
    group
        .join(3, Place::Tab { into: 2, index: 1 })
        .expect("join");
    group.activate(3);
    let Remains::Group(group) = group.without(3) else {
        panic!("two members remain");
    };
    assert_eq!(group.focus(), 2);
}

#[test]
fn a_stranger_leaving_changes_nothing() {
    let group = tabbed(1, 2);
    assert_eq!(group.clone().without(7), Remains::Group(group));
}

#[test]
fn relocating_moves_a_member_between_panes() {
    let mut group = Group::new(
        1,
        2,
        Place::Beside {
            pane: 1,
            side: Direction::Right,
        },
    )
    .expect("dock");
    group
        .join(3, Place::Tab { into: 2, index: 1 })
        .expect("join");
    group
        .relocate(3, Place::Tab { into: 1, index: 0 })
        .expect("relocate");
    assert_eq!(group.tabs_of(1), Some(&[3, 1][..]));
    assert_eq!(group.tabs_of(2), Some(&[2][..]));
    assert_eq!(group.focus(), 3);
}
