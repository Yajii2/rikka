use rikka_compositor_xwm::{TrayButton, XWindowId, XwmEvent};
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::support::session::{Session, wait_until};
use crate::support::x11::{atom, root};

const REQUEST_DOCK: u32 = 0;
const RED: u32 = 0x00ff_0000;
const SHOWN_RED: [u8; 4] = [255, 0, 0, 255];
const RIGHT_BUTTON: u8 = 3;

#[test]
fn docked_tray_icon_is_shown_pressed_and_gone() {
    let mut session = Session::start();
    let app = session.client();
    let manager = app
        .get_selection_owner(atom(&app, "_NET_SYSTEM_TRAY_S0"))
        .unwrap()
        .reply()
        .unwrap()
        .owner;
    assert_ne!(manager, x11rb::NONE, "the window manager hosts a tray");

    let icon = app.generate_id().unwrap();
    app.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        icon,
        root(&app),
        0,
        0,
        22,
        18,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new()
            .background_pixel(RED)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE),
    )
    .unwrap();
    app.change_property8(
        PropMode::REPLACE,
        icon,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"pidgin\0Pidgin\0",
    )
    .unwrap();
    let opcode = atom(&app, "_NET_SYSTEM_TRAY_OPCODE");
    app.send_event(
        false,
        manager,
        EventMask::NO_EVENT,
        ClientMessageEvent::new(32, manager, opcode, [0, REQUEST_DOCK, icon, 0, 0]),
    )
    .unwrap();
    app.flush().unwrap();

    let id = XWindowId::new(icon);
    let XwmEvent::TrayIconShown { name, picture, .. } = session.wait_for(
        "icon pixels",
        |event| matches!(event, XwmEvent::TrayIconShown { icon, .. } if *icon == id),
    ) else {
        unreachable!("the wait picks only shown icons");
    };
    assert_eq!(name, "Pidgin");
    assert_eq!((picture.width, picture.height), (22, 18));
    assert!(
        picture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == SHOWN_RED)
    );

    session
        .xwm
        .press_tray_icon(id, TrayButton::Right, (300, 40))
        .unwrap();
    session.flush();
    let mut pressed = Vec::new();
    wait_until(&app, "the click", |events| {
        pressed.extend(events.iter().filter_map(|event| match event {
            Event::ButtonPress(press) => Some((true, press.detail, press.root_x, press.root_y)),
            Event::ButtonRelease(release) => {
                Some((false, release.detail, release.root_x, release.root_y))
            }
            _ => None,
        }));
        pressed.len() >= 2
    });
    assert_eq!(
        pressed,
        [
            (true, RIGHT_BUTTON, 300, 40),
            (false, RIGHT_BUTTON, 300, 40)
        ]
    );
    let pointer = app.query_pointer(root(&app)).unwrap().reply().unwrap();
    assert_eq!((pointer.root_x, pointer.root_y), (300, 40));

    app.destroy_window(icon).unwrap();
    app.flush().unwrap();
    session.wait_for(
        "the icon leaving",
        |event| matches!(event, XwmEvent::TrayIconGone { icon } if *icon == id),
    );
}
