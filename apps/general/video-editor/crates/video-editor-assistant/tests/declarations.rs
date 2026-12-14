use serde_json::Value;
use video_editor_assistant::KIT;

fn repeated_choices(schema: &Value, found: &mut Vec<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Array(choices)) = fields.get("enum") {
                for (index, choice) in choices.iter().enumerate() {
                    if choices[..index].contains(choice) {
                        found.push(choice.to_string());
                    }
                }
            }
            fields
                .values()
                .for_each(|inner| repeated_choices(inner, found));
        }
        Value::Array(items) => items
            .iter()
            .for_each(|inner| repeated_choices(inner, found)),
        _ => {}
    }
}

#[test]
fn every_tool_declares_with_its_prompt() {
    let declared = KIT.declared().expect("the tools declare");
    let names: Vec<&str> = declared.iter().map(|tool| tool.name()).collect();
    assert_eq!(names.len(), 18);
    for expected in ["Project", "Edit", "Items", "Listen", "View", "Export"] {
        assert!(names.contains(&expected), "{names:?}");
    }
    KIT.offering("Video Editor").expect("an offering");
}

#[test]
fn every_choice_is_listed_once() {
    for tool in KIT.declared().expect("the tools declare") {
        let mut repeated = Vec::new();
        repeated_choices(tool.schema(), &mut repeated);
        assert!(repeated.is_empty(), "{}: {repeated:?}", tool.name());
    }
}
