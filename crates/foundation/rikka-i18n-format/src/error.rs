#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("invalid locale `{0}`")]
    InvalidLocale(String),
    #[error("invalid currency code `{0}`: expected three ISO 4217 letters")]
    InvalidCurrency(String),
    #[error("failed to load formatting data for `{locale}`: {reason}")]
    Data { locale: String, reason: String },
}
