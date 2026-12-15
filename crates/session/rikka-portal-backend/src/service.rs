use zbus::object_server::Interface;
use zbus::{Connection, connection};

const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

pub fn serve<I: Interface>(name: &'static str, interface: I) -> zbus::Result<Connection> {
    zbus::block_on(
        connection::Builder::session()
            .name(name)
            .serve_at(PORTAL_PATH, interface)
            .build(),
    )
}
