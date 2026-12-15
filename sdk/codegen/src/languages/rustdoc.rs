use crate::languages::wrap_where;

const WIDTH: usize = 100;
const HEADING: &str = "# ";
const ITEM: &str = "* ";
const ITEM_CONTINUATION: &str = "  ";

pub(crate) fn outer<S: AsRef<str>>(indent: &str, paragraphs: &[S]) -> String {
    block("///", indent, paragraphs)
}

pub(crate) fn inner<S: AsRef<str>>(paragraphs: &[S]) -> String {
    block("//!", "", paragraphs)
}

pub(crate) fn heading(title: &str) -> String {
    format!("{HEADING}{title}")
}

pub(crate) fn item(name: &str, text: &str) -> String {
    format!("{ITEM}`{name}` - {text}")
}

fn block<S: AsRef<str>>(marker: &str, indent: &str, paragraphs: &[S]) -> String {
    let paragraphs: Vec<&str> = paragraphs
        .iter()
        .map(AsRef::as_ref)
        .filter(|text| !text.is_empty())
        .collect();
    let prefix = format!("{indent}{marker}");
    let width = WIDTH.saturating_sub(prefix.len() + 1);
    let mut out = String::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let listed =
            index > 0 && paragraph.starts_with(ITEM) && paragraphs[index - 1].starts_with(ITEM);
        if index > 0 && !listed {
            out.push_str(&prefix);
            out.push('\n');
        }
        let lines = match (paragraph.starts_with(HEADING), paragraph.strip_prefix(ITEM)) {
            (true, _) => vec![(*paragraph).to_owned()],
            (false, Some(text)) => wrap(text, width - ITEM.len())
                .into_iter()
                .enumerate()
                .map(|(line, text)| match line {
                    0 => format!("{ITEM}{text}"),
                    _ => format!("{ITEM_CONTINUATION}{text}"),
                })
                .collect(),
            (false, None) => wrap(paragraph, width),
        };
        for line in lines {
            out.push_str(&format!("{prefix} {line}\n"));
        }
    }
    out
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    wrap_where(text, width, |word| !opens_block(word))
}

fn opens_block(word: &str) -> bool {
    let numbered = word.strip_suffix(['.', ')']).is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    });
    numbered || word.starts_with(['#', '-', '+', '*', '>', '|', '='])
}
