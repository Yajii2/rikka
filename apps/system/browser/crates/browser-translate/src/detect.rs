use rikka_languages::Language;

use crate::message::PageReport;

#[must_use]
pub fn detect(report: &PageReport) -> Option<Language> {
    let hint = report.lang.as_deref().and_then(Language::lookup);
    rikka_translate::detect(&report.sample, hint)
}
