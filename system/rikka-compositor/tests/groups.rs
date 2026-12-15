use rikka_compositor::{Extent, Injected};
use rikka_input::evdev::{KEY_LEFTCTRL, KEY_LEFTSHIFT};
use rikka_seam::Request;
use rikka_session::toplevels::{self, State, Toplevel as Listed};
use rikka_wayland_client::rikka_window_member_v1::State as Role;
use rikka_wayland_client::zxdg_toplevel_decoration_v1::Mode;

use crate::common::input::{LEFT, SUPER};
use crate::common::shortcuts::Announced;
use crate::common::{BTN_LEFT, Client, Harness, Toplevel, shows};

const EXTENT: Extent = Extent {
    width: 800,
    height: 600,
};

const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];

const KEY_PAGEDOWN: u32 = 109;
const KEY_U: u32 = 22;

const TILED: [u32; 4] = [5, 6, 7, 8];
const SUSPENDED: u32 = 9;

const STRIP: i32 = 39;

const GUIDE_STEP: f64 = 52.0;

const TITLE_GRIP: i32 = 24;

const MINIMUM_WIDTH: i32 = 300;

const SEAM_PULL: i32 = 60;

const SEAM_NUDGE: i32 = 30;

const EDGE_INSET: i32 = 5;

const SHOWN_GREEN: [u8; 4] = [0, 255, 0, 255];

const SHOWN_BLUE: [u8; 4] = [0, 0, 255, 255];

fn titled(client: &mut Client, tag: u32, title: &str, bgra: [u8; 4]) -> Toplevel {
    let window = client.toplevel(tag);
    window.toplevel.set_title(title);
    client.ack(&window.xdg, tag);
    let pixels = client.pixels(160, 120, tag);
    pixels.fill(0..120, bgra);
    client.show(&window.surface, &pixels);
    window
}

fn framed(client: &mut Client, tag: u32, title: &str, bgra: [u8; 4]) -> Toplevel {
    let window = client.decorated_toplevel(tag, Mode::ServerSide);
    window.toplevel.set_title(title);
    client.ack(&window.xdg, tag);
    let pixels = client.pixels(200, 140, tag);
    pixels.fill(0..140, bgra);
    client.show(&window.surface, &pixels);
    window
}

fn watch() -> Announced {
    let (announced, _): (Announced, State) =
        Announced::subscribe(Request::new(toplevels::CAPABILITY, toplevels::STATE));
    announced
}

fn listed<'a>(state: &'a State, title: &str) -> &'a Listed {
    state
        .toplevels
        .iter()
        .find(|toplevel| toplevel.title == title)
        .unwrap_or_else(|| panic!("{title} is listed"))
}

fn until_listed(
    announced: &mut Announced,
    what: &str,
    mut accept: impl FnMut(&State) -> bool,
) -> State {
    announced.until(
        toplevels::CAPABILITY,
        toplevels::CHANGED,
        what,
        |state: &State| state.toplevels.len() >= 2 && accept(state),
    )
}

fn grouped_together(state: &State) -> bool {
    let groups: Vec<u64> = state
        .toplevels
        .iter()
        .filter_map(|toplevel| toplevel.group.as_ref().map(|group| group.id))
        .collect();
    groups.len() == 2 && groups[0] == groups[1]
}

fn configured_with(client: &mut Client, tag: u32, what: &str, wanted: impl Fn(&[u32]) -> bool) {
    client.until(what, |recorded| {
        recorded
            .shell
            .last_configure(tag)
            .is_some_and(|configure| wanted(&configure.states))
    });
}

fn tiled_all(states: &[u32]) -> bool {
    TILED.iter().all(|state| states.contains(state))
}

fn drag(harness: &Harness, from: (f64, f64), to: (f64, f64), shifted: bool) {
    if shifted {
        harness.hold(&[KEY_LEFTSHIFT]);
    }
    harness.inject(&[
        Injected::PointerTo {
            x: from.0,
            y: from.1,
        },
        Injected::Button {
            code: BTN_LEFT,
            pressed: true,
        },
        Injected::PointerTo {
            x: from.0 + 12.0,
            y: from.1 + 12.0,
        },
        Injected::PointerTo { x: to.0, y: to.1 },
        Injected::PointerTo {
            x: to.0 + 1.0,
            y: to.1,
        },
        Injected::Button {
            code: BTN_LEFT,
            pressed: false,
        },
    ]);
    if shifted {
        harness.release(&[KEY_LEFTSHIFT]);
    }
}

fn dock_two_beside_one(harness: &Harness) -> State {
    let mut announced = watch();
    let state: State = harness.ask(Request::new(toplevels::CAPABILITY, toplevels::STATE));
    let (one, two) = (listed(&state, "one").bounds, listed(&state, "two").bounds);
    let centre = (
        f64::from(one.x) + f64::from(one.width) / 2.0,
        f64::from(one.y) + f64::from(one.height) / 2.0,
    );
    drag(
        harness,
        (f64::from(two.x + TITLE_GRIP), f64::from(two.y + 15)),
        (centre.0 + GUIDE_STEP, centre.1),
        true,
    );
    until_listed(&mut announced, "docked side by side", |state| {
        grouped_together(state)
            && state
                .toplevels
                .iter()
                .all(|toplevel| toplevel.group.as_ref().is_some_and(|group| group.shown))
    })
}

struct Tabbed {
    harness: Harness,
    client: Client,
    announced: Announced,
    state: State,
    one: Toplevel,
    _two: Toplevel,
}

fn tabbed() -> Tabbed {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let one = titled(&mut client, 1, "one", GREEN);
    let two = titled(&mut client, 2, "two", BLUE);
    let focused = two.surface.id();
    client.until("the newer window focused", |recorded| {
        recorded.shell.keyboard_on == Some(focused)
    });
    let mut announced = watch();
    harness.press(&[SUPER, KEY_LEFTCTRL, KEY_LEFTSHIFT, LEFT]);
    let state = until_listed(&mut announced, "both windows grouped", grouped_together);
    Tabbed {
        harness,
        client,
        announced,
        state,
        one,
        _two: two,
    }
}

#[test]
fn joining_left_tabs_the_focused_window_into_its_neighbour() {
    let Tabbed {
        harness: _harness,
        mut client,
        mut announced,
        state,
        ..
    } = tabbed();
    let (one, two) = (listed(&state, "one"), listed(&state, "two"));
    assert!(two.group.as_ref().expect("grouped").shown);
    assert!(!one.group.as_ref().expect("grouped").shown);
    assert!(two.group.as_ref().expect("grouped").focused);
    if one.on_screen {
        until_listed(&mut announced, "the covered tab tucked", |state| {
            !listed(state, "one").on_screen
        });
    }
    configured_with(&mut client, 1, "the hidden tab suspended", |states| {
        tiled_all(states) && states.contains(&SUSPENDED)
    });
    configured_with(&mut client, 2, "the shown tab tiled and live", |states| {
        tiled_all(states) && !states.contains(&SUSPENDED)
    });
    let sizes: Vec<(i32, i32)> = [1, 2]
        .iter()
        .filter_map(|tag| client.received.shell.last_configure(*tag))
        .map(|configure| (configure.width, configure.height))
        .collect();
    assert_eq!(sizes[0], sizes[1], "tabs share one pane");
}

#[test]
fn stepping_shows_the_next_tab_and_leaving_ungroups() {
    let Tabbed {
        harness,
        mut client,
        mut announced,
        ..
    } = tabbed();
    harness.press(&[SUPER, KEY_PAGEDOWN]);
    until_listed(&mut announced, "the other tab shown", |state| {
        listed(state, "one")
            .group
            .as_ref()
            .is_some_and(|group| group.shown && group.focused)
    });
    configured_with(&mut client, 2, "the left tab suspended", |states| {
        states.contains(&SUSPENDED)
    });

    harness.press(&[SUPER, KEY_LEFTSHIFT, KEY_U]);
    until_listed(&mut announced, "the group dissolved", |state| {
        state
            .toplevels
            .iter()
            .all(|toplevel| toplevel.group.is_none())
    });
    configured_with(&mut client, 1, "the released window untiled", |states| {
        !tiled_all(states) && !states.contains(&SUSPENDED)
    });
}

#[test]
fn a_closed_member_dissolves_its_group() {
    let Tabbed {
        harness: _harness,
        mut client,
        mut announced,
        one,
        ..
    } = tabbed();
    one.toplevel.destroy();
    one.xdg.destroy();
    client.roundtrip();
    announced.until(
        toplevels::CAPABILITY,
        toplevels::CHANGED,
        "the survivor stands alone",
        |state: &State| {
            state.toplevels.len() == 1 && state.toplevels.iter().all(|left| left.group.is_none())
        },
    );
}

#[test]
fn members_learn_their_grouping_and_a_well_replaces_the_strip() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let one = titled(&mut client, 1, "one", GREEN);
    let two = titled(&mut client, 2, "two", BLUE);
    let _plain = client.member(&one);
    let welled = client.member(&two);
    welled.set_well(0, 0, 160, 30);
    welled.commit();
    client.until("both members told they stand alone", |recorded| {
        recorded.group.state(1) == Some(Role::Standalone)
            && recorded.group.state(2) == Some(Role::Standalone)
    });
    let focused = two.surface.id();
    client.until("the newer window focused", |recorded| {
        recorded.shell.keyboard_on == Some(focused)
    });

    harness.press(&[SUPER, KEY_LEFTCTRL, KEY_LEFTSHIFT, LEFT]);
    client.until("both members told they are tabs", |recorded| {
        recorded.group.state(1) == Some(Role::Tab) && recorded.group.state(2) == Some(Role::Tab)
    });
    configured_with(&mut client, 2, "the welled member tiled", tiled_all);
    configured_with(&mut client, 1, "the plain member tiled", tiled_all);
    let height = |client: &Client, tag: u32| {
        client
            .received
            .shell
            .last_configure(tag)
            .map(|configure| configure.height)
            .expect("configured")
    };
    assert_eq!(
        height(&client, 1),
        height(&client, 2) - STRIP,
        "the plain member wears the compositor's strip, the welled one draws its own"
    );
}

#[test]
fn dropping_a_window_on_a_title_joins_it_as_a_tab() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let _one = framed(&mut client, 1, "one", GREEN);
    let _two = framed(&mut client, 2, "two", BLUE);
    let mut announced = watch();
    let state: State = harness.ask(Request::new(toplevels::CAPABILITY, toplevels::STATE));
    let (one, two) = (listed(&state, "one").bounds, listed(&state, "two").bounds);
    assert!(
        one.x + 10 < two.x,
        "the cascade leaves the first title free"
    );

    drag(
        &harness,
        (f64::from(two.x + TITLE_GRIP), f64::from(two.y + 15)),
        (f64::from(one.x + 10), f64::from(one.y + 15)),
        false,
    );
    let state = until_listed(&mut announced, "dropped as a tab", grouped_together);
    assert!(listed(&state, "two").group.as_ref().expect("grouped").shown);
    assert!(!listed(&state, "one").group.as_ref().expect("grouped").shown);
}

#[test]
fn shift_dropping_on_the_guide_docks_beside() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let _one = framed(&mut client, 1, "one", GREEN);
    let _two = framed(&mut client, 2, "two", BLUE);
    let state = dock_two_beside_one(&harness);
    let group = listed(&state, "one")
        .group
        .as_ref()
        .expect("grouped")
        .bounds;
    let (one, two) = (listed(&state, "one").bounds, listed(&state, "two").bounds);
    assert_eq!(one.y, two.y);
    assert_eq!(
        (one.x, two.x),
        (group.x, group.x + group.width / 2),
        "the guest docks on the right"
    );
}

#[test]
fn docked_members_keep_their_minimum_and_the_right_one_carries_the_buttons() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let one = framed(&mut client, 1, "one", GREEN);
    let two = framed(&mut client, 2, "two", BLUE);
    let _members = [client.member(&one), client.member(&two)];
    for window in [&one, &two] {
        window.toplevel.set_min_size(MINIMUM_WIDTH, 0);
        window.surface.commit();
    }
    client.until("both members told they stand alone", |recorded| {
        recorded.group.state(1) == Some(Role::Standalone)
            && recorded.group.state(2) == Some(Role::Standalone)
    });

    let state = dock_two_beside_one(&harness);
    client.until("the right pane carries the window buttons", |recorded| {
        recorded.group.state(1) == Some(Role::Pane)
            && recorded.group.state(2) == Some(Role::PaneWithButtons)
    });
    let group = listed(&state, "one")
        .group
        .as_ref()
        .expect("grouped")
        .bounds;
    assert!(
        group.width >= 2 * MINIMUM_WIDTH,
        "the group grows to hold both minimum widths, not {}",
        group.width
    );
    client.until("each pane configured to its minimum or more", |recorded| {
        [1, 2].into_iter().all(|tag| {
            recorded
                .shell
                .last_configure(tag)
                .is_some_and(|configure| configure.width >= MINIMUM_WIDTH)
        })
    });
}

#[test]
fn dragging_the_seam_between_docked_windows_reshapes_both() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let _one = framed(&mut client, 1, "one", GREEN);
    let _two = framed(&mut client, 2, "two", BLUE);
    let state = dock_two_beside_one(&harness);
    let seam = listed(&state, "two").bounds;
    let at = (f64::from(seam.x), f64::from(seam.y + seam.height / 2));
    let mut announced = watch();

    drag(&harness, at, (at.0 + f64::from(SEAM_PULL), at.1), false);
    until_listed(&mut announced, "the seam followed the pointer", |state| {
        listed(state, "two").bounds.x >= seam.x + SEAM_PULL
    });
}

#[test]
fn panes_stay_filled_while_the_seam_is_dragged() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let _devices = client.devices();
    let _one = framed(&mut client, 1, "one", GREEN);
    let _two = framed(&mut client, 2, "two", BLUE);
    let state = dock_two_beside_one(&harness);
    let group = listed(&state, "one")
        .group
        .as_ref()
        .expect("grouped")
        .bounds;
    let seam = listed(&state, "two").bounds.x;
    let y = f64::from(group.y + group.height / 2);
    let pulled = seam - SEAM_NUDGE;

    harness.inject(&[
        Injected::PointerTo {
            x: f64::from(seam),
            y,
        },
        Injected::Button {
            code: BTN_LEFT,
            pressed: true,
        },
        Injected::PointerTo {
            x: f64::from(seam - SEAM_NUDGE / 2),
            y,
        },
        Injected::PointerTo {
            x: f64::from(pulled),
            y,
        },
    ]);
    let inside = |x: i32| u32::try_from(x).expect("on screen");
    let (left, right, y) = (
        inside(pulled - EDGE_INSET),
        inside(group.x + group.width - EDGE_INSET),
        inside(group.y + group.height / 2),
    );
    harness.frame_where(move |snapshot| {
        shows(snapshot, left, y, SHOWN_GREEN) && shows(snapshot, right, y, SHOWN_BLUE)
    });
    harness.inject(&[Injected::Button {
        code: BTN_LEFT,
        pressed: false,
    }]);
}
