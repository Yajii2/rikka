use std::fmt;

use zbus::blocking::Connection;

use crate::profile::Profile;
use crate::proxies::{ADDRESSES, ProfilesProxy};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoldError {
    Unavailable,
    Unholdable(Profile),
    Refused(String),
}

impl fmt::Display for HoldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HoldError::Unavailable => formatter.write_str("this machine offers no power profiles"),
            HoldError::Unholdable(profile) => {
                write!(formatter, "the {} profile cannot be held", profile.name())
            }
            HoldError::Refused(reason) => {
                write!(formatter, "failed to hold a power profile: {reason}")
            }
        }
    }
}

impl std::error::Error for HoldError {}

pub struct ProfileHold {
    profiles: ProfilesProxy<'static>,
    cookie: u32,
}

impl fmt::Debug for ProfileHold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProfileHold")
            .field("cookie", &self.cookie)
            .finish_non_exhaustive()
    }
}

impl ProfileHold {
    pub fn acquire(
        profile: Profile,
        reason: &str,
        application: &str,
    ) -> Result<ProfileHold, HoldError> {
        if profile == Profile::Balanced {
            return Err(HoldError::Unholdable(profile));
        }
        let connection = Connection::system().map_err(|_| HoldError::Unavailable)?;
        let mut last = HoldError::Unavailable;
        for address in &ADDRESSES {
            let Some(profiles) = address.proxy(&connection) else {
                continue;
            };
            match profiles.hold_profile(profile.name(), reason, application) {
                Ok(cookie) => return Ok(ProfileHold { profiles, cookie }),
                Err(zbus::Error::MethodError(name, _, _))
                    if name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown" => {}
                Err(error) => last = HoldError::Refused(error.to_string()),
            }
        }
        Err(last)
    }
}

impl Drop for ProfileHold {
    fn drop(&mut self) {
        if let Err(error) = self.profiles.release_profile(self.cookie) {
            tracing::debug!("failed to release a power profile hold: {error}");
        }
    }
}
