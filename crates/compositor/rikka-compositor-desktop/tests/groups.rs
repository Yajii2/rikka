use rikka_compositor_desktop::{
    Drawn, Error, Frame, Hit, NewWindow, Placement, SceneLayers, Target, Visibility, WindowId,
    Workspace,
};
use rikka_compositor_types::OutputId;

use crate::common::{World, point, rect, under};

struct Grouped {
    world: World,
    output: OutputId,
    group: WindowId,
    left: WindowId,
    right: WindowId,
}

fn grouped() -> Grouped {
    let mut world = World::new(2);
    let output = world.output(rect(0, 0, 1000, 800));
    let left = world.window(rect(100, 100, 300, 400));
    let right = world.window(rect(400, 100, 300, 400));
    let group = world
        .desktop
        .add_window(NewWindow::group(rect(100, 100, 600, 400)))
        .expect("a group");
    world.desktop.embed(left, group).expect("embed left");
    world.desktop.embed(right, group).expect("embed right");
    Grouped {
        world,
        output,
        group,
        left,
        right,
    }
}

fn drawn_windows(world: &World, output: OutputId) -> Vec<WindowId> {
    world
        .drawn(output, SceneLayers::ALL)
        .into_iter()
        .filter_map(|drawn| match drawn {
            Drawn::Surface {
                target: Target::Window(window),
                ..
            } => Some(window),
            Drawn::Surface { .. } | Drawn::Snapshot { .. } => None,
        })
        .collect()
}

#[test]
fn members_draw_at_the_group_position_in_member_order() {
    let Grouped {
        mut world,
        output,
        group,
        left,
        right,
    } = grouped();
    let above = world.window(rect(0, 0, 50, 50));
    assert_eq!(
        world.desktop.stacking().collect::<Vec<_>>(),
        vec![group, above]
    );
    assert_eq!(drawn_windows(&world, output), vec![left, right, above]);
    world
        .desktop
        .order_members(group, &[right, left])
        .expect("reorder");
    world.desktop.raise(group).expect("raise");
    assert_eq!(drawn_windows(&world, output), vec![above, right, left]);
    assert_eq!(world.desktop.unit_of(left), group);
    assert_eq!(world.desktop.unit_of(above), above);
}

#[test]
fn tucked_members_are_neither_drawn_nor_hit() {
    let Grouped {
        mut world,
        output,
        left,
        right,
        ..
    } = grouped();
    if let Some(record) = world.desktop.window_mut(right) {
        record.set_geometry(rect(100, 100, 300, 400));
    }
    world.desktop.set_tucked(left, true).expect("tuck");
    assert_eq!(
        world.desktop.window(left).map(|record| record.visibility()),
        Some(Visibility::Tucked)
    );
    assert_eq!(drawn_windows(&world, output), vec![right]);
    assert_eq!(
        under(&world, 150.0, 150.0, SceneLayers::ALL),
        Some(Target::Window(right))
    );
}

#[test]
fn members_refuse_their_own_stacking_minimizing_and_workspaces() {
    let Grouped {
        mut world,
        output,
        left,
        ..
    } = grouped();
    assert_eq!(world.desktop.raise(left), Err(Error::Embedded(left)));
    assert_eq!(world.desktop.minimize(left), Err(Error::Embedded(left)));
    assert_eq!(
        world
            .desktop
            .move_to_workspace(left, Workspace::new(output, 2)),
        Err(Error::Embedded(left))
    );
}

#[test]
fn the_group_carries_its_members_away_and_back() {
    let Grouped {
        mut world,
        output,
        group,
        left,
        right,
    } = grouped();
    world.desktop.set_tucked(right, true).expect("tuck");
    world.desktop.minimize(group).expect("minimize");
    let visibility = |world: &World, id| world.desktop.window(id).map(|record| record.visibility());
    assert_eq!(visibility(&world, left), Some(Visibility::Minimized));
    assert_eq!(visibility(&world, right), Some(Visibility::Minimized));
    world.desktop.unminimize(group).expect("unminimize");
    assert_eq!(visibility(&world, left), Some(Visibility::Shown));
    assert_eq!(visibility(&world, right), Some(Visibility::Tucked));

    let second = Workspace::new(output, 2);
    world
        .desktop
        .move_to_workspace(group, second)
        .expect("move group");
    assert_eq!(
        world
            .desktop
            .window(left)
            .and_then(|record| record.workspace()),
        Some(second)
    );
    assert_eq!(
        visibility(&world, left),
        Some(Visibility::OnHiddenWorkspace)
    );
    let switch = world
        .desktop
        .show_workspace(second)
        .expect("show")
        .expect("a switch");
    assert_eq!(switch.arriving, vec![left]);
    assert_eq!(visibility(&world, right), Some(Visibility::Tucked));
}

#[test]
fn releasing_puts_the_member_right_above_its_group() {
    let Grouped {
        mut world,
        group,
        left,
        right,
        ..
    } = grouped();
    let above = world.window(rect(0, 0, 50, 50));
    world.desktop.set_tucked(left, true).expect("tuck");
    world.desktop.release(left).expect("release");
    assert_eq!(
        world.desktop.stacking().collect::<Vec<_>>(),
        vec![group, left, above]
    );
    assert_eq!(world.desktop.members(group), &[right]);
    assert_eq!(
        world.desktop.window(left).map(|record| record.visibility()),
        Some(Visibility::Shown)
    );
    world.desktop.remove_window(group);
    assert_eq!(
        world.desktop.stacking().collect::<Vec<_>>(),
        vec![right, left, above]
    );
    assert_eq!(
        world.desktop.window(right).and_then(|record| record.host()),
        None
    );
}

#[test]
fn embedding_refuses_groups_and_grouped_windows() {
    let Grouped {
        mut world,
        group,
        left,
        ..
    } = grouped();
    let other = world
        .desktop
        .add_window(NewWindow::group(rect(0, 0, 10, 10)))
        .expect("a group");
    assert_eq!(
        world.desktop.embed(left, other),
        Err(Error::NotEmbeddable(left))
    );
    assert_eq!(
        world.desktop.embed(other, group),
        Err(Error::NotEmbeddable(other))
    );
    assert_eq!(world.desktop.embed(group, left), Err(Error::NotGroup(left)));
}

#[test]
fn wells_and_the_group_reach_belong_to_the_compositor() {
    let Grouped {
        mut world,
        group,
        left,
        ..
    } = grouped();
    if let Some(record) = world.desktop.window_mut(left) {
        record.set_well(Some(rect(10, 0, 200, 30)));
    }
    if let Some(record) = world.desktop.window_mut(group) {
        record.set_frame(Frame { title: 0, reach: 8 });
    }
    let hit = |world: &World, x, y| {
        world
            .desktop
            .hit_under(&world.trees, point(x, y), |_| SceneLayers::ALL)
    };
    assert_eq!(
        hit(&world, 150.0, 110.0),
        Some(Hit::Frame {
            window: left,
            local: point(50.0, 10.0),
        })
    );
    assert!(matches!(hit(&world, 150.0, 200.0), Some(Hit::Surface(_))));
    assert_eq!(
        hit(&world, 95.0, 300.0),
        Some(Hit::Frame {
            window: group,
            local: point(-5.0, 200.0),
        })
    );
    assert_eq!(hit(&world, 80.0, 300.0), None);
}

#[test]
fn a_fullscreen_group_reports_its_covering_member() {
    let Grouped {
        mut world,
        output,
        group,
        left,
        right,
    } = grouped();
    let screen = rect(0, 0, 1000, 800);
    for (id, geometry) in [(group, screen), (left, screen)] {
        if let Some(record) = world.desktop.window_mut(id) {
            record.set_geometry(geometry);
            record.set_placement(Placement::Fullscreen);
        }
    }
    world.desktop.set_tucked(right, true).expect("tuck");
    assert_eq!(world.desktop.fullscreen_on(output), Some(left));
}
