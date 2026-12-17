use rikka_i18n_format::ListKind;

use crate::formats;

#[test]
fn lists_join_with_the_locale_conjunction() {
    let items = ["apples", "pears", "plums"];
    let en = formats("en");
    assert_eq!(en.list(&items, ListKind::And), "apples, pears, and plums");
    assert_eq!(en.list(&items, ListKind::Or), "apples, pears, or plums");
    assert_eq!(en.list(&items[..2], ListKind::And), "apples and pears");
    assert_eq!(
        formats("ja").list(&items, ListKind::And),
        "apples、pears、plums"
    );
}
