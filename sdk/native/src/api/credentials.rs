use std::sync::Arc;

pub(crate) use crate::credentials::{Credential, CredentialNames, Credentials};
use crate::ffi;

pub(crate) fn credentials_store(
    credentials: &Credentials,
    name: &str,
    secret: &str,
) -> ffi::Status {
    credentials.store(name, secret)
}

pub(crate) fn credentials_lookup(credentials: &Credentials, name: &str) -> Arc<Credential> {
    credentials.lookup(name)
}

pub(crate) fn credentials_remove(credentials: &Credentials, name: &str) -> ffi::Status {
    credentials.remove(name)
}

pub(crate) fn credentials_list(credentials: &Credentials) -> Arc<CredentialNames> {
    credentials.list()
}

pub(crate) fn credential_found(credential: &Credential) -> bool {
    credential.is_found()
}

pub(crate) fn credential_secret(credential: &Credential) -> String {
    credential.secret().to_owned()
}

pub(crate) fn credential_error_message(credential: &Credential) -> String {
    credential.error_message().to_owned()
}

pub(crate) fn credential_names_count(names: &CredentialNames) -> usize {
    names.count()
}

pub(crate) fn credential_names_name(names: &CredentialNames, index: usize) -> String {
    names.name(index).to_owned()
}

pub(crate) fn credential_names_error_message(names: &CredentialNames) -> String {
    names.error_message().to_owned()
}
