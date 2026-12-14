pub(crate) fn strip(source: &str) -> String {
    let mut plain = String::with_capacity(source.len());
    let mut characters = source.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                plain.push(character);
                while let Some(inner) = characters.next() {
                    plain.push(inner);
                    match inner {
                        '\\' => plain.extend(characters.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if characters.peek() == Some(&'/') => {
                for skipped in characters.by_ref() {
                    if skipped == '\n' {
                        plain.push('\n');
                        break;
                    }
                }
            }
            '/' if characters.peek() == Some(&'*') => {
                characters.next();
                let mut previous = '\0';
                for skipped in characters.by_ref() {
                    if previous == '*' && skipped == '/' {
                        break;
                    }
                    previous = skipped;
                }
            }
            _ => plain.push(character),
        }
    }
    without_trailing_commas(&plain)
}

fn without_trailing_commas(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut pending: Option<usize> = None;
    for character in source.chars() {
        if in_string {
            out.push(character);
            match (escaped, character) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match character {
            ',' => {
                pending = Some(out.len());
                out.push(character);
            }
            '}' | ']' => {
                if let Some(comma) = pending.take() {
                    out.remove(comma);
                }
                out.push(character);
            }
            '"' => {
                pending = None;
                in_string = true;
                out.push(character);
            }
            whitespace if whitespace.is_whitespace() => out.push(whitespace),
            other => {
                pending = None;
                out.push(other);
            }
        }
    }
    out
}
