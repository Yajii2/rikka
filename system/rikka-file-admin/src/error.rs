use rikka_file_admin_protocol::SERVICE;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("failed to serve {SERVICE} on the system bus: {0}")]
    Serve(#[source] zbus::Error),
    #[error("failed to follow departures on the system bus: {0}")]
    Departures(#[source] zbus::Error),
}

pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;
