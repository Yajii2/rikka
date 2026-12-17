use rikka_translate::{Node, OutputNode, Translation, Unit, UnitError, UnitLimit};
use rikka_types::Choice;
use serde_json::{Map, Value, json};

use crate::display::Display;
use crate::error::{Error, Limit, Result};

const MAX_UNITS: usize = 200;
const MAX_SAMPLE_CHARS: usize = 4_000;
const MAX_LANGUAGE_CHARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Page(PageReport),
    Watch(Watch),
    Translate(Request),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageReport {
    pub lang: Option<String>,
    pub sample: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    pub top: bool,
    pub session: Option<u64>,
    pub display: Option<Display>,
    pub translator: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub session: u64,
    pub units: Vec<Unit>,
}

impl Message {
    pub fn parse(body: &Value) -> Result<Message> {
        let object = body.as_object().ok_or(Error::Malformed("message"))?;
        let kind = object
            .get("kind")
            .and_then(Value::as_str)
            .ok_or(Error::Malformed("kind"))?;
        match kind {
            "page" => page(object).map(Message::Page),
            "watch" => watch(object).map(Message::Watch),
            "translate" => request(object).map(Message::Translate),
            other => Err(Error::UnknownKind(other.chars().take(32).collect())),
        }
    }
}

fn page(object: &Map<String, Value>) -> Result<PageReport> {
    let lang = match object.get("lang") {
        None | Some(Value::Null) => None,
        Some(lang) => Some(lang.as_str().ok_or(Error::Malformed("lang"))?.trim()),
    };
    if lang.is_some_and(|lang| lang.chars().count() > MAX_LANGUAGE_CHARS) {
        return Err(Error::TooLarge(Limit::Language));
    }
    let sample = object
        .get("sample")
        .and_then(Value::as_str)
        .ok_or(Error::Malformed("sample"))?;
    if sample.chars().count() > MAX_SAMPLE_CHARS {
        return Err(Error::TooLarge(Limit::Sample));
    }
    Ok(PageReport {
        lang: lang.filter(|lang| !lang.is_empty()).map(str::to_owned),
        sample: sample.to_owned(),
    })
}

fn watch(object: &Map<String, Value>) -> Result<Watch> {
    let top = object
        .get("top")
        .and_then(Value::as_bool)
        .ok_or(Error::Malformed("top"))?;
    let session = match object.get("session") {
        None | Some(Value::Null) => None,
        Some(session) => Some(session.as_u64().ok_or(Error::Malformed("session"))?),
    };
    let display = match object.get("display") {
        None | Some(Value::Null) => None,
        Some(display) => Some(
            display
                .as_str()
                .and_then(Display::from_slug)
                .ok_or(Error::Malformed("display"))?,
        ),
    };
    let translator = object
        .get("translator")
        .and_then(Value::as_bool)
        .ok_or(Error::Malformed("translator"))?;
    Ok(Watch {
        top,
        session,
        display,
        translator,
    })
}

fn request(object: &Map<String, Value>) -> Result<Request> {
    let session = object
        .get("session")
        .and_then(Value::as_u64)
        .ok_or(Error::Malformed("session"))?;
    let units = object
        .get("units")
        .and_then(Value::as_array)
        .ok_or(Error::Malformed("units"))?;
    if units.len() > MAX_UNITS {
        return Err(Error::TooLarge(Limit::Units));
    }
    Ok(Request {
        session,
        units: units.iter().map(unit).collect::<Result<_>>()?,
    })
}

fn unit(value: &Value) -> Result<Unit> {
    let object = value.as_object().ok_or(Error::Malformed("unit"))?;
    let pre = match object.get("pre") {
        None | Some(Value::Null) => false,
        Some(pre) => pre.as_bool().ok_or(Error::Malformed("pre"))?,
    };
    let nodes = object
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or(Error::Malformed("nodes"))?;
    let unit = Unit::new(nodes_of(nodes)?)?;
    Ok(match pre {
        true => unit.preformatted(),
        false => unit,
    })
}

fn nodes_of(values: &[Value]) -> Result<Vec<Node>> {
    values.iter().map(node).collect()
}

fn node(value: &Value) -> Result<Node> {
    if let Some(text) = value.as_str() {
        return Ok(Node::Text(text.to_owned()));
    }
    let object = value.as_object().ok_or(Error::Malformed("node"))?;
    let id = object
        .get("i")
        .and_then(Value::as_u64)
        .ok_or(Error::Malformed("i"))?;
    let id = u32::try_from(id).map_err(|_| UnitError::TooLarge(UnitLimit::Id))?;
    match (object.get("keep"), object.get("nodes")) {
        (Some(keep), None) => Ok(Node::Keep {
            id,
            text: keep.as_str().ok_or(Error::Malformed("keep"))?.to_owned(),
        }),
        (None, Some(nodes)) => Ok(Node::Element {
            id,
            nodes: nodes_of(nodes.as_array().ok_or(Error::Malformed("nodes"))?)?,
        }),
        _ => Err(Error::Malformed("keep or nodes")),
    }
}

#[must_use]
pub fn reply(translation: &Translation) -> Value {
    let units: Vec<Value> = translation
        .outputs
        .iter()
        .map(|output| json!({ "nodes": nodes_json(&output.nodes) }))
        .collect();
    json!({ "units": units })
}

fn nodes_json(nodes: &[OutputNode]) -> Vec<Value> {
    nodes
        .iter()
        .map(|node| match node {
            OutputNode::Text(text) => Value::String(text.clone()),
            OutputNode::Keep(id) => json!({ "i": id }),
            OutputNode::Element { id, nodes } => json!({ "i": id, "nodes": nodes_json(nodes) }),
        })
        .collect()
}
