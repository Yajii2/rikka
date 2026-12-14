use rikka_compositor::{Extent, Snapshot};
use rikka_wayland_client::rikka_shadow_manager_v1::RikkaShadowManagerV1;
use rikka_wayland_client::wl_compositor::WlCompositor;
use rikka_wayland_client::wl_surface::WlSurface;
use rikka_wayland_client::zwlr_layer_shell_v1::Layer;
use rikka_wayland_client::zwlr_layer_surface_v1::{Anchor, ZwlrLayerSurfaceV1};

use crate::common::client::Client;
use crate::common::{Harness, shows};

const EXTENT: Extent = Extent {
    width: 320,
    height: 240,
};

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [0, 0, 255, 255];
const SHOWN_RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

const SHADOWED: [(&str, &str); 1] = [(
    "rikka.appearance",
    "shadows = true\nshadow-softness = 16.0\nshadow-spread = 0.0\nshadow-offset-x = 0.0\n\
     shadow-offset-y = 0.0\nshadow-opacity = 1.0\nshadow-unfocused-opacity = 1.0\n",
)];

const CARD: (i32, i32, i32, i32) = (100, 60, 120, 120);

const NEAR: u32 = 4;

const FAR: u32 = 60;

const DARKER: u8 = 230;

fn darkened(snapshot: &Snapshot, x: u32, y: u32) -> bool {
    snapshot
        .pixel(x, y)
        .is_some_and(|[red, green, blue, _]| red < DARKER && green < DARKER && blue < DARKER)
}

fn white_desktop(harness: &Harness, client: &mut Client) -> (WlSurface, ZwlrLayerSurfaceV1) {
    let desktop = client.layer_on(Layer::Bottom, 1, Anchor::all(), (0, 0), -1);
    let white = client.pixels(EXTENT.width as i32, EXTENT.height as i32, 1);
    white.fill(0..EXTENT.height as i32, WHITE);
    client.show(&desktop.0, &white);
    harness.frame_where(|snapshot| shows(snapshot, 160, 120, WHITE));
    desktop
}

fn bounds_of(snapshot: &Snapshot, colour: [u8; 4]) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..snapshot.height() {
        for x in 0..snapshot.width() {
            if shows(snapshot, x, y, colour) {
                bounds = Some(match bounds {
                    Some((left, top, right, bottom)) => {
                        (left.min(x), top.min(y), right.max(x), bottom.max(y))
                    }
                    None => (x, y, x, y),
                });
            }
        }
    }
    bounds
}

#[test]
fn layer_casts_a_shadow_around_its_declared_region_and_never_beneath_it() {
    let harness = Harness::full(EXTENT, &SHADOWED);
    let mut client = harness.client();
    let _desktop = white_desktop(&harness, &mut client);
    let compositor: WlCompositor = client.global(6);
    let shadows: RikkaShadowManagerV1 = client.global(1);

    let (panel, _panel_layer) = client.layer(2, Anchor::all(), (0, 0), -1);
    let shadow = shadows.get_shadow(&panel);
    let card = compositor.create_region();
    card.add(CARD.0, CARD.1, CARD.2, CARD.3);
    shadow.set_region(Some(&card));
    let clear = client.pixels(EXTENT.width as i32, EXTENT.height as i32, 2);
    clear.fill(0..EXTENT.height as i32, CLEAR);
    client.show(&panel, &clear);

    let (left, middle) = (CARD.0 as u32, (CARD.1 + CARD.3 / 2) as u32);
    let shaded = harness.frame_where(move |snapshot| darkened(snapshot, left - NEAR, middle));
    assert!(
        shows(&shaded, left + CARD.2 as u32 / 2, middle, WHITE),
        "nothing is drawn beneath the card: {:?}",
        shaded.pixel(left + CARD.2 as u32 / 2, middle)
    );
    assert!(
        shows(&shaded, left - FAR, middle, WHITE),
        "the shadow fades out"
    );

    shadow.set_region(None);
    panel.commit();
    client.roundtrip();
    harness.frame_where(move |snapshot| shows(snapshot, left - NEAR, middle, WHITE));
}

#[test]
fn window_casts_a_shadow_past_its_edges() {
    let harness = Harness::full(EXTENT, &SHADOWED);
    let mut client = harness.client();
    let _desktop = white_desktop(&harness, &mut client);

    let window = client.toplevel(3);
    client.ack(&window.xdg, window.tag);
    let pixels = client.pixels(120, 80, 3);
    pixels.fill(0..80, RED);
    client.show(&window.surface, &pixels);

    let shown = harness.frame_where(|snapshot| {
        bounds_of(snapshot, SHOWN_RED).is_some_and(|(left, top, right, bottom)| {
            right - left > 100
                && bottom - top > 60
                && darkened(snapshot, left - NEAR, (top + bottom) / 2)
        })
    });
    let (left, top, right, bottom) = bounds_of(&shown, SHOWN_RED).expect("the window is shown");
    let middle = (top + bottom) / 2;
    let away = match left >= FAR {
        true => left - FAR,
        false => right + FAR,
    };
    assert!(
        shows(&shown, away, middle, WHITE),
        "the shadow fades out: {:?}",
        shown.pixel(away, middle)
    );
}
