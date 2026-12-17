use rikka_sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

use rikka_i18n_catalog::{Args, Locale};

use crate::i18n::I18n;

static GLOBAL: LazyLock<RwLock<Arc<I18n>>> = LazyLock::new(|| RwLock::new(Arc::new(I18n::empty())));

static GENERATION: AtomicU64 = AtomicU64::new(0);

struct Choice {
    desktop: Option<String>,
    program: Option<String>,
}

static CHOICE: RwLock<Choice> = RwLock::new(Choice {
    desktop: None,
    program: None,
});

/// Installs catalogs, in the language the program chose if it chose one.
pub fn install(i18n: I18n) {
    let chosen = CHOICE
        .read()
        .program
        .as_deref()
        .and_then(|tag| tag.parse::<Locale>().ok())
        .and_then(|requested| i18n.negotiate([&requested]));
    let i18n = match chosen {
        Some(locale) if &locale != i18n.locale() => i18n.with_locale(locale),
        _ => i18n,
    };
    *GLOBAL.write() = Arc::new(i18n);
    GENERATION.fetch_add(1, Ordering::Release);
}

/// Follows a change of the desktop's language unless the program chose its own, and says
/// whether the language changed.
pub fn follow_desktop_language(tag: &str) -> bool {
    let chose = {
        let mut choice = CHOICE.write();
        choice.desktop = Some(tag.to_owned());
        choice.program.is_some()
    };
    !chose && switch_language(tag)
}

/// Pins the program's language, or follows the desktop's again with `None`.
pub fn choose_language(tag: Option<&str>) -> Locale {
    let desktop = {
        let mut choice = CHOICE.write();
        choice.program = tag.map(str::to_owned);
        choice.desktop.clone()
    };
    let tag = tag
        .map(str::to_owned)
        .or(desktop)
        .or_else(|| Locale::system().map(|locale| locale.to_string()));
    if let Some(tag) = tag {
        switch_language(&tag);
    }
    current_locale()
}

fn switch_language(tag: &str) -> bool {
    let before = current_locale();
    set_language(tag).is_some_and(|locale| locale != before)
}

pub fn global() -> Arc<I18n> {
    Arc::clone(&GLOBAL.read())
}

fn with_global<R>(read: impl FnOnce(&I18n) -> R) -> R {
    read(&GLOBAL.read())
}

pub fn set_locale(locale: Locale) {
    let switched = global().with_locale(locale);
    install(switched);
}

pub fn set_language(tag: &str) -> Option<Locale> {
    let requested: Locale = tag.parse().ok()?;
    let negotiated = with_global(|i18n| i18n.negotiate([&requested]))?;
    if negotiated != current_locale() {
        set_locale(negotiated.clone());
    }
    Some(negotiated)
}

pub fn current_locale() -> Locale {
    with_global(|i18n| i18n.locale().clone())
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

pub fn translate(key: &str) -> Option<Arc<str>> {
    with_global(|i18n| i18n.translate(key))
}

pub fn tr(key: &str) -> Arc<str> {
    with_global(|i18n| i18n.tr(key))
}

pub(crate) fn tr_with(key: &str, args: &Args<'_>) -> Arc<str> {
    with_global(|i18n| i18n.tr_with(key, args))
}
