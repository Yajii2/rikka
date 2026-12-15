use rikka_innertube::Walk;
use serde_json::json;

#[test]
fn message_reads_simple_text_and_runs() {
    let node = json!({
        "title": { "runs": [{ "text": "Never " }, { "text": "Gonna" }] },
        "views": { "simpleText": "1.8B views" },
        "items": [{ "label": "first" }],
    });
    assert_eq!(node.message(&["title"]).as_deref(), Some("Never Gonna"));
    assert_eq!(node.message(&["views"]).as_deref(), Some("1.8B views"));
    assert_eq!(node.text_at(&["items", "0", "label"]), Some("first"));
    assert!(node.message(&["missing"]).is_none());
}

#[test]
fn every_collects_nested_matches_in_order() {
    let node = json!({
        "a": { "videoId": "one" },
        "b": [{ "videoId": "two" }, { "c": { "videoId": "three" } }],
    });
    let ids: Vec<&str> = node
        .every("videoId")
        .into_iter()
        .filter_map(|value| value.as_str())
        .collect();
    assert_eq!(ids, ["one", "two", "three"]);
    assert_eq!(node.first("videoId").and_then(|v| v.as_str()), Some("one"));
}
