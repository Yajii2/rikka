pub(super) const WIDTH: usize = 100;
pub(super) const INDENT: usize = 4;
const CALL_WIDTH: usize = 60;
const CHAIN_WIDTH: usize = 60;
const STRUCT_LITERAL_WIDTH: usize = 18;
const ASSIGNMENT: &str = "let ";

pub(super) fn pad(indent: usize) -> String {
    " ".repeat(indent)
}

pub(super) fn call(
    indent: usize,
    lead: &str,
    callee: &str,
    arguments: &[String],
    tail: &str,
) -> Vec<String> {
    match call_line(indent, lead, callee, arguments, tail) {
        Some(line) => vec![line],
        None => vertical(
            indent,
            &format!("{lead}{callee}("),
            arguments,
            &format!("){tail}"),
        ),
    }
}

pub(super) fn unsafe_call(
    indent: usize,
    lead: &str,
    callee: &str,
    arguments: &[String],
    tail: &str,
) -> Vec<String> {
    let close = format!(" }}{tail}");
    if let Some(line) = call_line(
        indent,
        &format!("{lead}unsafe {{ "),
        callee,
        arguments,
        &close,
    ) {
        return vec![line];
    }
    if lead.starts_with(ASSIGNMENT)
        && let Some(line) = call_line(indent + INDENT, "unsafe { ", callee, arguments, &close)
    {
        return vec![format!("{}{}", pad(indent), lead.trim_end()), line];
    }
    let mut lines = vec![format!("{}{lead}unsafe {{", pad(indent))];
    lines.extend(call(indent + INDENT, "", callee, arguments, ""));
    lines.push(format!("{}}}{tail}", pad(indent)));
    lines
}

pub(super) fn chain(indent: usize, links: &[String]) -> Vec<String> {
    let line = links.join(".");
    if line.len() <= CHAIN_WIDTH && indent + line.len() <= WIDTH {
        return vec![format!("{}{line}", pad(indent))];
    }
    let mut lines = vec![format!("{}{}", pad(indent), links[0])];
    lines.extend(
        links[1..]
            .iter()
            .map(|link| format!("{}.{link}", pad(indent + INDENT))),
    );
    lines
}

pub(super) fn struct_literal(
    indent: usize,
    lead: &str,
    name: &str,
    fields: &[String],
    tail: &str,
) -> Vec<String> {
    let joined = fields.join(", ");
    let line = format!("{}{lead}{name} {{ {joined} }}{tail}", pad(indent));
    if joined.len() <= STRUCT_LITERAL_WIDTH && line.len() <= WIDTH {
        return vec![line];
    }
    vertical(
        indent,
        &format!("{lead}{name} {{"),
        fields,
        &format!("}}{tail}"),
    )
}

pub(super) struct Signature {
    pub(super) head: String,
    pub(super) params: Vec<String>,
    pub(super) returns: Option<String>,
    pub(super) bounds: Vec<String>,
}

impl Signature {
    pub(super) fn render(&self, indent: usize) -> Vec<String> {
        let returns = self
            .returns
            .as_ref()
            .map_or(String::new(), |returns| format!(" -> {returns}"));
        let single = format!(
            "{}{}({}){returns}",
            pad(indent),
            self.head,
            self.params.join(", ")
        );
        let brace = format!("{}{{", pad(indent));
        if self.bounds.is_empty() {
            let line = format!("{single} {{");
            if line.len() <= WIDTH {
                return vec![line];
            }
            return vertical(
                indent,
                &format!("{}(", self.head),
                &self.params,
                &format!("){returns} {{"),
            );
        }
        let mut lines = match single.len() <= WIDTH {
            true => vec![single, format!("{}where", pad(indent))],
            false => {
                let close = match self.returns {
                    Some(_) => format!("){returns}"),
                    None => ") where".to_owned(),
                };
                let mut lines = vertical(indent, &format!("{}(", self.head), &self.params, &close);
                if self.returns.is_some() {
                    lines.push(format!("{}where", pad(indent)));
                }
                lines
            }
        };
        lines.extend(
            self.bounds
                .iter()
                .map(|bound| format!("{}{bound},", pad(indent + INDENT))),
        );
        lines.push(brace);
        lines
    }
}

pub(super) fn indented(indent: usize, lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| match line.is_empty() {
            true => "\n".to_owned(),
            false => format!("{}{line}\n", pad(indent)),
        })
        .collect()
}

fn call_line(
    indent: usize,
    lead: &str,
    callee: &str,
    arguments: &[String],
    tail: &str,
) -> Option<String> {
    let joined = arguments.join(", ");
    let line = format!("{}{lead}{callee}({joined}){tail}", pad(indent));
    (joined.len() <= CALL_WIDTH && line.len() <= WIDTH).then_some(line)
}

pub(super) fn vertical(indent: usize, open: &str, items: &[String], close: &str) -> Vec<String> {
    let mut lines = vec![format!("{}{open}", pad(indent))];
    lines.extend(
        items
            .iter()
            .map(|item| format!("{}{item},", pad(indent + INDENT))),
    );
    lines.push(format!("{}{close}", pad(indent)));
    lines
}
