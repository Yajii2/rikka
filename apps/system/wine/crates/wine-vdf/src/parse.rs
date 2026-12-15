use crate::error::{Error, Result};
use crate::section::{Section, Value};

const DEEPEST: usize = 64;

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Open,
    Close,
    Condition,
}

struct Lexer<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
}

impl Lexer<'_> {
    fn next_token(&mut self) -> Result<Option<(Token, usize)>> {
        loop {
            let Some(&ch) = self.rest.peek() else {
                return Ok(None);
            };
            match ch {
                '\n' => {
                    self.line += 1;
                    self.rest.next();
                }
                ch if ch.is_whitespace() => {
                    self.rest.next();
                }
                '/' => {
                    self.rest.next();
                    if self.rest.peek() != Some(&'/') {
                        return Err(Error::Unexpected {
                            line: self.line,
                            found: "/".to_owned(),
                        });
                    }
                    while self.rest.peek().is_some_and(|&next| next != '\n') {
                        self.rest.next();
                    }
                }
                '{' => {
                    self.rest.next();
                    return Ok(Some((Token::Open, self.line)));
                }
                '}' => {
                    self.rest.next();
                    return Ok(Some((Token::Close, self.line)));
                }
                '[' => {
                    let line = self.line;
                    for next in self.rest.by_ref() {
                        if next == ']' {
                            return Ok(Some((Token::Condition, line)));
                        }
                    }
                    return Err(Error::Unexpected {
                        line,
                        found: "[".to_owned(),
                    });
                }
                '"' => {
                    self.rest.next();
                    return self.quoted().map(Some);
                }
                _ => return Ok(Some((Token::Word(self.bare()), self.line))),
            }
        }
    }

    fn quoted(&mut self) -> Result<(Token, usize)> {
        let line = self.line;
        let mut word = String::new();
        while let Some(ch) = self.rest.next() {
            match ch {
                '"' => return Ok((Token::Word(word), line)),
                '\\' => match self.rest.next() {
                    Some('n') => word.push('\n'),
                    Some('t') => word.push('\t'),
                    Some(escaped @ ('\\' | '"')) => word.push(escaped),
                    Some(other) => {
                        word.push('\\');
                        word.push(other);
                    }
                    None => break,
                },
                '\n' => {
                    self.line += 1;
                    word.push('\n');
                }
                ch => word.push(ch),
            }
        }
        Err(Error::Unterminated { line })
    }

    fn bare(&mut self) -> String {
        let mut word = String::new();
        while let Some(&ch) = self.rest.peek() {
            if ch.is_whitespace() || matches!(ch, '{' | '}' | '"') {
                break;
            }
            word.push(ch);
            self.rest.next();
        }
        word
    }
}

pub fn parse(text: &str) -> Result<Section> {
    let mut lexer = Lexer {
        rest: text.trim_start_matches('\u{feff}').chars().peekable(),
        line: 1,
    };
    let root = section(&mut lexer, 0, None)?;
    Ok(root)
}

fn section(lexer: &mut Lexer<'_>, depth: usize, opened: Option<usize>) -> Result<Section> {
    if depth > DEEPEST {
        return Err(Error::Depth(DEEPEST));
    }
    let mut built = Section::default();
    let mut pending: Option<(String, usize)> = None;
    loop {
        let Some((token, line)) = lexer.next_token()? else {
            if let Some((_, line)) = pending {
                return Err(Error::Missing { line });
            }
            return match opened {
                Some(line) => Err(Error::Unclosed { line }),
                None => Ok(built),
            };
        };
        match (token, pending.take()) {
            (Token::Word(word), None) => pending = Some((word, line)),
            (Token::Word(word), Some((key, _))) => built.entries.push((key, Value::Text(word))),
            (Token::Open, Some((key, _))) => {
                let nested = section(lexer, depth + 1, Some(line))?;
                built.entries.push((key, Value::Section(nested)));
            }
            (Token::Close, None) if opened.is_some() => return Ok(built),
            (Token::Condition, None) => {}
            (Token::Condition, Some(key)) => pending = Some(key),
            (Token::Open, None) => {
                return Err(Error::Unexpected {
                    line,
                    found: "{".to_owned(),
                });
            }
            (Token::Close, _) => {
                return Err(Error::Unexpected {
                    line,
                    found: "}".to_owned(),
                });
            }
        }
    }
}
