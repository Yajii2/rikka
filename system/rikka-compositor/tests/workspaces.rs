use rikka_compositor::{Extent, Snapshot};
use rikka_seam::Request;
use rikka_session::workspaces::{CAPABILITY, SHOW, STATE, State};
use rikka_test_display::Client;
use rikka_wayland_client::ext_workspace_group_handle_v1::{self, ExtWorkspaceGroupHandleV1};
use rikka_wayland_client::ext_workspace_handle_v1::{
    self, ExtWorkspaceHandleV1, WorkspaceCapabilities,
};
use rikka_wayland_client::ext_workspace_manager_v1::{self, ExtWorkspaceManagerV1};
use rikka_wayland_client::wl_compositor::WlCompositor;
use rikka_wayland_client::wl_output::{self, WlOutput};
use rikka_wayland_client::zwlr_layer_shell_v1::Layer;
use rikka_wayland_client::zwlr_layer_surface_v1::Anchor;

use crate::common::{Harness, PATIENCE, shows};

const EXTENT: Extent = Extent {
    width: 320,
    height: 240,
};

const BAR_HEIGHT: i32 = 16;

const WALLPAPER: [u8; 4] = [0, 255, 0, 255];
const BAR: [u8; 4] = [255, 0, 0, 255];
const GAME: [u8; 4] = [0, 0, 255, 255];
const SHOWN_WALLPAPER: [u8; 4] = [0, 255, 0, 255];
const SHOWN_BAR: [u8; 4] = [0, 0, 255, 255];
const SHOWN_GAME: [u8; 4] = [255, 0, 0, 255];

const LEFT: (u32, u32) = (40, 120);
const MIDDLE: (u32, u32) = (160, 120);
const RIGHT: (u32, u32) = (300, 120);
const ON_BAR: (u32, u32) = (160, 8);

#[derive(Debug, Default)]
struct Listed {
    groups: Vec<Group>,
    workspaces: Vec<Workspace>,
    done: usize,
}

#[derive(Debug)]
struct Group {
    handle: ExtWorkspaceGroupHandleV1,
    outputs: Vec<WlOutput>,
    members: Vec<ExtWorkspaceHandleV1>,
    removed: bool,
}

#[derive(Debug)]
struct Workspace {
    handle: ExtWorkspaceHandleV1,
    name: String,
    coordinates: Vec<u32>,
    active: bool,
    capabilities: WorkspaceCapabilities,
    removed: bool,
}

impl Listed {
    fn workspace(&mut self, handle: &ExtWorkspaceHandleV1) -> Option<&mut Workspace> {
        self.workspaces
            .iter_mut()
            .find(|workspace| workspace.handle == *handle)
    }

    fn group(&mut self, handle: &ExtWorkspaceGroupHandleV1) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.handle == *handle)
    }

    fn active(&self) -> Vec<&str> {
        self.workspaces
            .iter()
            .filter(|workspace| workspace.active && !workspace.removed)
            .map(|workspace| workspace.name.as_str())
            .collect()
    }

    fn named(&self, name: &str) -> &ExtWorkspaceHandleV1 {
        &self
            .workspaces
            .iter()
            .find(|workspace| workspace.name == name)
            .expect("workspace listed")
            .handle
    }
}

fn on_wl_output(_: &mut Listed, _: WlOutput, _: wl_output::Event) {}

fn on_ext_workspace_manager_v1(
    listed: &mut Listed,
    _: ExtWorkspaceManagerV1,
    event: ext_workspace_manager_v1::Event,
) {
    match event {
        ext_workspace_manager_v1::Event::WorkspaceGroup { workspace_group } => {
            listed.groups.push(Group {
                handle: workspace_group,
                outputs: Vec::new(),
                members: Vec::new(),
                removed: false,
            });
        }
        ext_workspace_manager_v1::Event::Workspace { workspace } => {
            listed.workspaces.push(Workspace {
                handle: workspace,
                name: String::new(),
                coordinates: Vec::new(),
                active: false,
                capabilities: WorkspaceCapabilities::empty(),
                removed: false,
            });
        }
        ext_workspace_manager_v1::Event::Done => listed.done += 1,
        _ => {}
    }
}

fn on_ext_workspace_group_handle_v1(
    listed: &mut Listed,
    handle: ExtWorkspaceGroupHandleV1,
    event: ext_workspace_group_handle_v1::Event,
) {
    let Some(group) = listed.group(&handle) else {
        return;
    };
    match event {
        ext_workspace_group_handle_v1::Event::OutputEnter { output } => {
            group.outputs.push(output);
        }
        ext_workspace_group_handle_v1::Event::WorkspaceEnter { workspace } => {
            group.members.push(workspace);
        }
        ext_workspace_group_handle_v1::Event::WorkspaceLeave { workspace } => {
            group.members.retain(|member| *member != workspace);
        }
        ext_workspace_group_handle_v1::Event::Removed => group.removed = true,
        _ => {}
    }
}

fn on_ext_workspace_handle_v1(
    listed: &mut Listed,
    handle: ExtWorkspaceHandleV1,
    event: ext_workspace_handle_v1::Event,
) {
    let Some(workspace) = listed.workspace(&handle) else {
        return;
    };
    match event {
        ext_workspace_handle_v1::Event::Name { name } => workspace.name = name,
        ext_workspace_handle_v1::Event::Coordinates { coordinates } => {
            workspace.coordinates = coordinates
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| u32::from_ne_bytes(*bytes))
                .collect();
        }
        ext_workspace_handle_v1::Event::State { state } => {
            workspace.active = state.contains(ext_workspace_handle_v1::State::ACTIVE);
        }
        ext_workspace_handle_v1::Event::Capabilities { capabilities } => {
            workspace.capabilities = capabilities
        }
        ext_workspace_handle_v1::Event::Removed => workspace.removed = true,
        _ => {}
    }
}

fn lister(harness: &Harness) -> Client<Listed> {
    Client::connect_to(harness.socket(), |queue| {
        queue.on::<WlOutput>(on_wl_output);
        queue.on::<ExtWorkspaceManagerV1>(on_ext_workspace_manager_v1);
        queue.on::<ExtWorkspaceGroupHandleV1>(on_ext_workspace_group_handle_v1);
        queue.on::<ExtWorkspaceHandleV1>(on_ext_workspace_handle_v1);
    })
    .with_patience(PATIENCE)
}

fn showing(harness: &Harness) -> usize {
    let state: State = harness.ask(Request::new(CAPABILITY, STATE));
    state.displays[0].showing
}

fn show(harness: &Harness, number: usize) {
    let _: () = harness
        .ask(Request::new(CAPABILITY, SHOW).encode(&serde_json::json!({ "number": number })));
}

fn showing_at(snapshot: &Snapshot, at: (u32, u32), expected: [u8; 4]) -> bool {
    shows(snapshot, at.0, at.1, expected)
}

#[test]
fn wallpaper_and_bar_stay_while_a_fullscreen_window_slides_in() {
    let harness = Harness::full(EXTENT, &[]);
    let mut client = harness.client();
    let compositor: WlCompositor = client.global(6);
    let (width, height) = (EXTENT.width as i32, EXTENT.height as i32);

    let (wallpaper, _wallpaper_layer) =
        client.layer_on(Layer::Background, 1, Anchor::all(), (0, 0), -1);
    let wallpaper_pixels = client.pixels(width, height, 1);
    wallpaper_pixels.fill(0..height, WALLPAPER);
    client.show(&wallpaper, &wallpaper_pixels);
    let (bar, _bar_layer) = client.layer(
        2,
        Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
        (0, BAR_HEIGHT as u32),
        BAR_HEIGHT,
    );
    let bar_pixels = client.pixels(width, BAR_HEIGHT, 2);
    bar_pixels.fill(0..BAR_HEIGHT, BAR);
    client.show(&bar, &bar_pixels);

    show(&harness, 2);
    let game = client.toplevel(3);
    game.toplevel.set_fullscreen(None);
    client.until("fullscreen configure", |recorded| {
        recorded
            .shell
            .last_configure(3)
            .is_some_and(|configured| (configured.width, configured.height) == (width, height))
    });
    client.ack(&game.xdg, game.tag);
    let opaque = compositor.create_region();
    opaque.add(0, 0, width, height);
    game.surface.set_opaque_region(Some(&opaque));
    let game_pixels = client.pixels(width, height, 3);
    game_pixels.fill(0..height, GAME);
    client.show(&game.surface, &game_pixels);
    harness.frame_where(|snapshot| {
        showing_at(snapshot, LEFT, SHOWN_GAME) && showing_at(snapshot, ON_BAR, SHOWN_GAME)
    });

    show(&harness, 1);
    harness.frame_where(|snapshot| {
        showing_at(snapshot, LEFT, SHOWN_WALLPAPER)
            && showing_at(snapshot, RIGHT, SHOWN_WALLPAPER)
            && showing_at(snapshot, ON_BAR, SHOWN_BAR)
    });

    show(&harness, 2);
    let sliding = harness.frame_where(|snapshot| {
        showing_at(snapshot, RIGHT, SHOWN_GAME) && !showing_at(snapshot, MIDDLE, SHOWN_GAME)
    });
    assert!(
        showing_at(&sliding, LEFT, SHOWN_WALLPAPER),
        "wallpaper shows beside the arriving fullscreen window: {:?}",
        sliding.pixel(LEFT.0, LEFT.1)
    );
    assert!(
        showing_at(&sliding, ON_BAR, SHOWN_BAR),
        "bar shows while the fullscreen window slides in: {:?}",
        sliding.pixel(ON_BAR.0, ON_BAR.1)
    );
    harness.frame_where(|snapshot| {
        showing_at(snapshot, LEFT, SHOWN_GAME) && showing_at(snapshot, ON_BAR, SHOWN_GAME)
    });
}

#[test]
fn workspace_activation_updates_active_state() {
    let harness = Harness::full(EXTENT, &[]);
    let mut lister = lister(&harness);
    let manager: ExtWorkspaceManagerV1 = lister.global(1);
    lister.until("first workspace list", |listed| listed.done > 0);

    lister.received.named("3").activate();
    manager.commit();
    lister.until("workspace 3 active", |listed| listed.active() == ["3"]);
    assert_eq!(showing(&harness), 3);

    lister.received.named("7").deactivate();
    lister.received.named("7").remove();
    manager.commit();
    lister.roundtrip();
    assert_eq!(lister.received.active(), ["3"]);

    show(&harness, 5);
    lister.until("workspace 5 active", |listed| listed.active() == ["5"]);
}
