use zbus::blocking::Connection;
use zbus::proxy::CacheProperties;

pub(crate) struct Address {
    pub(crate) service: &'static str,
    pub(crate) path: &'static str,
    pub(crate) interface: &'static str,
}

impl Address {
    pub(crate) fn proxy(&self, connection: &Connection) -> Option<ProfilesProxy<'static>> {
        ProfilesProxy::builder(connection)
            .destination(self.service)
            .ok()?
            .path(self.path)
            .ok()?
            .interface(self.interface)
            .ok()?
            .cache_properties(CacheProperties::No)
            .build()
            .ok()
    }
}

pub(crate) static ADDRESSES: [Address; 2] = [
    Address {
        service: "org.freedesktop.UPower.PowerProfiles",
        path: "/org/freedesktop/UPower/PowerProfiles",
        interface: "org.freedesktop.UPower.PowerProfiles",
    },
    Address {
        service: "net.hadess.PowerProfiles",
        path: "/net/hadess/PowerProfiles",
        interface: "net.hadess.PowerProfiles",
    },
];

#[zbus::proxy(
    interface = "org.freedesktop.UPower.PowerProfiles",
    default_service = "org.freedesktop.UPower.PowerProfiles",
    default_path = "/org/freedesktop/UPower/PowerProfiles",
    gen_async = false
)]
pub(crate) trait Profiles {
    #[zbus(property)]
    fn active_profile(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn set_active_profile(&self, profile: &str) -> zbus::Result<()>;

    fn hold_profile(&self, profile: &str, reason: &str, application_id: &str) -> zbus::Result<u32>;

    fn release_profile(&self, cookie: u32) -> zbus::Result<()>;
}
