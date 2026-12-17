use std::collections::HashSet;

use rikka_languages::Language;

use crate::error::{UnitError, UnitLimit};

const MAX_UNIT_CHARS: usize = 20_000;
const MAX_DEPTH: usize = 32;
const MAX_ID: u32 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub(crate) pre: bool,
    pub(crate) nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Text(String),
    Keep { id: u32, text: String },
    Element { id: u32, nodes: Vec<Node> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub nodes: Vec<OutputNode>,
    pub source: Option<Language>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputNode {
    Text(String),
    Keep(u32),
    Element { id: u32, nodes: Vec<OutputNode> },
}

impl Unit {
    pub fn new(nodes: Vec<Node>) -> Result<Unit, UnitError> {
        Validator::default().nodes(&nodes, 0)?;
        Ok(Unit { pre: false, nodes })
    }

    #[must_use]
    pub fn preformatted(mut self) -> Unit {
        self.pre = true;
        self
    }

    pub(crate) fn has_text(&self) -> bool {
        fn any(nodes: &[Node]) -> bool {
            nodes.iter().any(|node| match node {
                Node::Text(text) => !text.trim().is_empty(),
                Node::Keep { .. } => false,
                Node::Element { nodes, .. } => any(nodes),
            })
        }
        any(&self.nodes)
    }

    pub(crate) fn untouched(&self) -> Output {
        fn copy(nodes: &[Node]) -> Vec<OutputNode> {
            nodes
                .iter()
                .map(|node| match node {
                    Node::Text(text) => OutputNode::Text(text.clone()),
                    Node::Keep { id, .. } => OutputNode::Keep(*id),
                    Node::Element { id, nodes } => OutputNode::Element {
                        id: *id,
                        nodes: copy(nodes),
                    },
                })
                .collect()
        }
        Output {
            nodes: copy(&self.nodes),
            source: None,
        }
    }
}

#[derive(Default)]
struct Validator {
    ids: HashSet<u32>,
    chars: usize,
}

impl Validator {
    fn nodes(&mut self, nodes: &[Node], depth: usize) -> Result<(), UnitError> {
        if depth > MAX_DEPTH {
            return Err(UnitError::TooLarge(UnitLimit::Depth));
        }
        for node in nodes {
            match node {
                Node::Text(text) => self.text(text)?,
                Node::Keep { id, text } => {
                    self.id(*id)?;
                    self.text(text)?;
                }
                Node::Element { id, nodes } => {
                    self.id(*id)?;
                    self.nodes(nodes, depth + 1)?;
                }
            }
        }
        Ok(())
    }

    fn id(&mut self, id: u32) -> Result<(), UnitError> {
        if id > MAX_ID {
            return Err(UnitError::TooLarge(UnitLimit::Id));
        }
        if !self.ids.insert(id) {
            return Err(UnitError::DuplicateId(id));
        }
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), UnitError> {
        self.chars += text.chars().count();
        if self.chars > MAX_UNIT_CHARS {
            return Err(UnitError::TooLarge(UnitLimit::Text));
        }
        Ok(())
    }
}
