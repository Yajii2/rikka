use rikka_i18n::{Label, tr};
use rikka_translate::Failure;

#[must_use]
pub fn failure_label(failure: Failure) -> Label {
    match failure {
        Failure::Offline => tr!("translation.failure-offline"),
        Failure::Busy => tr!("translation.failure-busy"),
        Failure::Unsupported => tr!("translation.failure-unsupported"),
        Failure::Service => tr!("translation.failure-service"),
    }
}
