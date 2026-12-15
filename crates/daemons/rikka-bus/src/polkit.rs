use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::future::{Either, select};
use serde::Serialize;
use zbus::Connection;
use zbus::names::UniqueName;
use zbus::{self, OwnedVariant, Type, Variant};
use zruntime::SharedRuntime;

pub const AUTHORITY: &str = "org.freedesktop.PolicyKit1";

const ALLOW_USER_INTERACTION: u32 = 1;

static NEXT_CANCELLATION_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, thiserror::Error)]
pub enum AuthorizationError {
    #[error("the caller has no unique bus name")]
    Anonymous,
    #[error("cannot encode the polkit subject: {0}")]
    Subject(#[source] zbus::Error),
    #[error("polkit is unavailable: {0}")]
    Unavailable(#[source] Box<zbus::Error>),
    #[error("polkit authorization check for {action} failed: {source}")]
    Check {
        action: String,
        #[source]
        source: Box<zbus::Error>,
    },
    #[error("authorization timed out after {minutes} minutes")]
    TimedOut { minutes: u64 },
    #[error("cannot time the authorization check: {0}")]
    Timer(#[source] std::io::Error),
}

pub async fn authorize(
    connection: &Connection,
    caller: Option<&UniqueName<'_>>,
    action: &str,
    timeout: Duration,
) -> Result<bool, AuthorizationError> {
    let caller = caller.ok_or(AuthorizationError::Anonymous)?;
    let subject = Subject::bus_name(caller.as_str()).map_err(AuthorizationError::Subject)?;
    let authority = AuthorityProxy::new(connection)
        .await
        .map_err(|error| AuthorizationError::Unavailable(Box::new(error)))?;

    let cancellation_id = format!(
        "{action}-{}-{}",
        std::process::id(),
        NEXT_CANCELLATION_ID.fetch_add(1, Ordering::Relaxed)
    );
    let check = authority.check_authorization(
        &subject,
        action,
        HashMap::new(),
        ALLOW_USER_INTERACTION,
        &cancellation_id,
    );
    let deadline = SharedRuntime::current()
        .map_err(AuthorizationError::Timer)?
        .sleep(timeout);
    match select(std::pin::pin!(check), deadline).await {
        Either::Left((result, _)) => {
            let (authorized, _, _) = result.map_err(|source| AuthorizationError::Check {
                action: action.to_owned(),
                source: Box::new(source),
            })?;
            Ok(authorized)
        }
        Either::Right(_) => {
            if let Err(error) = authority.cancel_check_authorization(&cancellation_id).await {
                tracing::warn!(%error, "failed to cancel authorization check");
            }
            Err(AuthorizationError::TimedOut {
                minutes: timeout.as_secs() / 60,
            })
        }
    }
}

#[derive(Debug, Serialize, Type)]
pub struct Subject {
    kind: String,
    details: HashMap<String, OwnedVariant>,
}

impl Subject {
    pub fn session(id: &str) -> zbus::Result<Subject> {
        Subject::new("unix-session", "session-id", id)
    }

    pub fn bus_name(name: &str) -> zbus::Result<Subject> {
        Subject::new("system-bus-name", "name", name)
    }

    fn new(kind: &str, key: &str, value: &str) -> zbus::Result<Subject> {
        Ok(Subject {
            kind: kind.to_owned(),
            details: HashMap::from([(
                key.to_owned(),
                OwnedVariant::try_from(Variant::from(value))?,
            )]),
        })
    }
}

#[zbus::proxy(
    interface = "org.freedesktop.PolicyKit1.Authority",
    default_service = "org.freedesktop.PolicyKit1",
    default_path = "/org/freedesktop/PolicyKit1/Authority"
)]
pub trait Authority {
    fn register_authentication_agent(
        &self,
        subject: &Subject,
        locale: &str,
        object_path: &str,
    ) -> zbus::Result<()>;

    fn unregister_authentication_agent(
        &self,
        subject: &Subject,
        object_path: &str,
    ) -> zbus::Result<()>;

    fn check_authorization(
        &self,
        subject: &Subject,
        action_id: &str,
        details: HashMap<&str, &str>,
        flags: u32,
        cancellation_id: &str,
    ) -> zbus::Result<(bool, bool, HashMap<String, String>)>;

    fn cancel_check_authorization(&self, cancellation_id: &str) -> zbus::Result<()>;
}
