use std::sync::Arc;

use crate::application::current_services;
use crate::ffi;
use crate::wake_lock::Wake;
pub(crate) use crate::wake_lock::WakeLock;

pub(crate) fn wake_lock_new(kind: ffi::WakeKind, reason: &str) -> Arc<WakeLock> {
    let wake = match kind {
        ffi::WakeKind::Display => Wake::Display,
        ffi::WakeKind::System => Wake::System,
    };
    let who = current_services().map_or_else(
        || {
            std::env::args_os()
                .next()
                .map(|program| program.to_string_lossy().into_owned())
                .unwrap_or_default()
        },
        |services| services.name().to_owned(),
    );
    Arc::new(WakeLock::acquire(wake, who, reason.to_owned()))
}

pub(crate) fn wake_lock_stop(lock: &WakeLock) {
    lock.stop();
}

pub(crate) fn wake_lock_is_held(lock: &WakeLock) -> bool {
    lock.is_held()
}
