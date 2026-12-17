use zbus::Connection;
use zbus::connection::Builder;

/// The bus a service joins: the person's session bus, or a private session's bus by address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Bus {
    Session,
    Address(String),
}

impl Bus {
    pub fn builder(&self) -> Builder<'_> {
        match self {
            Bus::Session => Builder::session(),
            Bus::Address(address) => Builder::address(address.as_str()),
        }
    }

    pub fn connect(&self) -> zbus::Result<Connection> {
        zbus::block_on(self.builder().build())
    }
}
