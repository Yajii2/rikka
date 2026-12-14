use serde_json::json;
use video_editor_assistant::{ClipRef, EditStep, Order, Step, Time, order};

#[test]
fn edit_steps_read_times_clips_and_choices() {
    let Order::Change(change) = order(
        "edit",
        json!({
            "name": "Tighten",
            "steps": [
                {"op": "trim", "clips": ["c4", 5], "edge": "tail", "by": "-0.5s", "ripple": true},
                {"op": "split", "at": "00:00:01:12"},
                {"op": "extract", "spans": [{"from": 10, "to": "playhead"}]},
            ]
        }),
    )
    .expect("parsed") else {
        panic!("a change");
    };
    assert_eq!(change.name, "Tighten");
    match &change.steps[0] {
        Step::Edit(EditStep::Trim {
            targets, ripple, ..
        }) => {
            assert_eq!(targets.clips, vec![ClipRef(4), ClipRef(5)]);
            assert!(ripple);
        }
        other => panic!("{other:?}"),
    }
    match &change.steps[1] {
        Step::Edit(EditStep::Split { targets, at }) => {
            assert!(targets.is_none());
            assert_eq!(*at, Time::Timecode("00:00:01:12".to_owned()));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn mistakes_are_refused_with_the_valid_choices() {
    let cases = [
        (
            "edit",
            json!({"name": "x", "steps": [{"op": "cut"}]}),
            "is no op here",
        ),
        (
            "edit",
            json!({"name": "x", "steps": [{"op": "delete", "clips": ["c1"], "ripples": true}]}),
            "`ripples` is no field of `delete`",
        ),
        (
            "edit",
            json!({"name": "x", "steps": [{"op": "split", "at": "soon"}]}),
            "is no time",
        ),
        (
            "transitions",
            json!({"name": "x", "steps": [{"op": "set", "clip": "c1", "edge": "head", "kind": "fade"}]}),
            "is no transition",
        ),
        (
            "edit",
            json!({"name": " ", "steps": [{"op": "detach", "clips": [1]}]}),
            "cannot be empty",
        ),
        ("view", json!({"at": ["1s"], "cuts": true}), "not both"),
        ("save", json!({"path": "/tmp/cut.mp4"}), ".rcut"),
        (
            "media",
            json!({"paths": ["films/a.mp4"]}),
            "no absolute path",
        ),
    ];
    for (tool, input, reason) in cases {
        let refusal = order(tool, input).expect_err("refused");
        assert!(refusal.contains(reason), "{tool}: {refusal}");
    }
}
