use std::sync::mpsc::{self, Receiver};

use rikka_bus::Bus;
use rikka_screensaver::ScreenSaver;
use rikka_test_bus::{PrivateBus, TIMEOUT};
use zbus::{Connection, Proxy};

const NAME: &str = "org.freedesktop.ScreenSaver";

fn client(path: &'static str) -> (Connection, Proxy<'static>) {
    let connection = zbus::block_on(Connection::session()).expect("a client connection opens");
    let proxy = zbus::block_on(Proxy::new(&connection, NAME, path, NAME))
        .expect("the screen saver is served");
    (connection, proxy)
}

fn next(changes: &Receiver<bool>) -> bool {
    changes
        .recv_timeout(TIMEOUT)
        .expect("the inhibition state changes")
}

#[test]
fn inhibitions_last_until_released_or_their_program_leaves() {
    let Some(_bus) = PrivateBus::start() else {
        return;
    };
    let (sender, changes) = mpsc::channel();
    let screensaver = ScreenSaver::start(&Bus::Session, move |inhibited| {
        sender.send(inhibited).expect("the test listens");
    })
    .expect("the name is free on a private bus");

    let (_player, player) = client("/org/freedesktop/ScreenSaver");
    let cookie: u32 = zbus::block_on(player.call("Inhibit", &("Player", "Playing a video")))
        .expect("inhibiting succeeds");
    assert!(next(&changes));
    let held = screensaver.inhibitions();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].application, "Player");
    assert_eq!(held[0].reason, "Playing a video");

    let (_other, other) = client("/ScreenSaver");
    let _: () = zbus::block_on(other.call("UnInhibit", &(cookie,)))
        .expect("releasing a foreign cookie is answered");
    assert_eq!(
        screensaver.inhibitions().len(),
        1,
        "only the program holding an inhibition releases it"
    );

    let _: () = zbus::block_on(player.call("UnInhibit", &(cookie,))).expect("releasing succeeds");
    assert!(!next(&changes));

    let (leaving, slides) = client("/ScreenSaver");
    let _: u32 = zbus::block_on(slides.call("Inhibit", &("Slides", "Presenting")))
        .expect("inhibiting succeeds");
    assert!(next(&changes));
    drop(slides);
    drop(leaving);
    assert!(
        !next(&changes),
        "leaving the bus ends a program's inhibitions"
    );
    assert!(screensaver.inhibitions().is_empty());
}
