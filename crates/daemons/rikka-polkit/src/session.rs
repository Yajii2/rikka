use rikka_bus::login::{self, ManagerProxy};
use zbus::Connection;

use crate::error::{Error, Result};

pub(crate) fn id(connection: &Connection) -> Result<String> {
    match ask(connection) {
        Ok(id) => Ok(id),
        Err(error) => {
            tracing::debug!("logind session lookup failed ({error}), using XDG_SESSION_ID");
            std::env::var("XDG_SESSION_ID").map_err(|_| Error::Sessionless(error.to_string()))
        }
    }
}

fn ask(connection: &Connection) -> zbus::Result<String> {
    let manager = zbus::block_on(ManagerProxy::new(connection))?;
    let path = login::current_session(&manager)?;
    zbus::block_on(login::session_proxy(connection, path)?.id())
}
