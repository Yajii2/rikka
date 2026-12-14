use crate::common::{Server, Wayland};
use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_compositor_output::shadow_region;
use rikka_wayland_client::{rikka_shadow_manager_v1, wl_surface};

type Manager = rikka_shadow_manager_v1::RikkaShadowManagerV1;

fn casting(server: &Server, surface: &wl_surface::WlSurface) -> Option<Vec<Rect<i32, Logical>>> {
    let protocol_id = surface.id();
    server.call(move |state| {
        let id = state.surface(protocol_id);
        shadow_region(&state.surfaces, id).map(|region| region.iter().collect())
    })
}

fn manager(client: &mut Wayland) -> Manager {
    let manager: Manager = client.global(1);
    client.roundtrip();
    manager
}

#[test]
fn casting_region_applies_on_commit() {
    let server = Server::start();
    let mut client = server.connect();
    let manager = manager(&mut client);
    let surface = client.surface();
    let shadow = manager.get_shadow(&surface);
    let region = client.region(&[(4, 4, 30, 20)]);
    shadow.set_region(Some(&region));
    client.roundtrip();
    assert_eq!(casting(&server, &surface), None);

    surface.commit();
    client.roundtrip();
    let card = Rect::new(Point::new(4, 4), Size::new(30, 20));
    assert_eq!(casting(&server, &surface), Some(vec![card]));
    assert_eq!(server.call(|state| state.shadow_commits.len()), 1);

    shadow.set_region(None);
    surface.commit();
    client.roundtrip();
    assert_eq!(casting(&server, &surface), None);
}

#[test]
fn destroying_the_shadow_stops_casting_on_the_next_commit() {
    let server = Server::start();
    let mut client = server.connect();
    let manager = manager(&mut client);
    let surface = client.surface();
    let shadow = manager.get_shadow(&surface);
    let region = client.region(&[(0, 0, 10, 10)]);
    shadow.set_region(Some(&region));
    surface.commit();
    client.roundtrip();
    assert!(casting(&server, &surface).is_some());

    shadow.destroy();
    client.roundtrip();
    assert!(casting(&server, &surface).is_some());

    surface.commit();
    client.roundtrip();
    assert_eq!(casting(&server, &surface), None);

    let again = manager.get_shadow(&surface);
    again.set_region(Some(&region));
    surface.commit();
    client.roundtrip();
    assert!(casting(&server, &surface).is_some());
}
