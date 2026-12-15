use crate::escape::{decode_until, encode};

const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_BINARY: u32 = 3;
const REG_MULTI_SZ: u32 = 7;
const HEX_LINE: usize = 76;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    String(String),
    ExpandString(String),
    MultiString(Vec<String>),
    Dword(u32),
    Binary { kind: u32, bytes: Vec<u8> },
}

impl Data {
    pub(crate) fn parse(raw: &str) -> Option<Data> {
        if let Some(quoted) = raw.strip_prefix('"') {
            let decoded = decode_until(quoted, '"')?;
            return Some(Data::String(decoded.text));
        }
        if let Some(rest) = raw.strip_prefix("str(") {
            let (kind, rest) = rest.split_once("):\"")?;
            let decoded = decode_until(rest, '"')?.text;
            return match u32::from_str_radix(kind, 16).ok()? {
                REG_SZ => Some(Data::String(decoded)),
                REG_EXPAND_SZ => Some(Data::ExpandString(decoded)),
                REG_MULTI_SZ => {
                    let mut items: Vec<String> = decoded.split('\0').map(str::to_owned).collect();
                    while items.last().is_some_and(String::is_empty) {
                        items.pop();
                    }
                    Some(Data::MultiString(items))
                }
                _ => None,
            };
        }
        if let Some(digits) = raw.strip_prefix("dword:") {
            return u32::from_str_radix(digits.trim(), 16).ok().map(Data::Dword);
        }
        let (kind, bytes) = if let Some(bytes) = raw.strip_prefix("hex:") {
            (REG_BINARY, bytes)
        } else {
            let rest = raw.strip_prefix("hex(")?;
            let (kind, bytes) = rest.split_once("):")?;
            (u32::from_str_radix(kind, 16).ok()?, bytes)
        };
        let joined: String = bytes
            .split("\\\n")
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("");
        let bytes = joined
            .split(',')
            .filter(|byte| !byte.is_empty())
            .map(|byte| u8::from_str_radix(byte.trim(), 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        Some(Data::Binary { kind, bytes })
    }

    pub(crate) fn render(&self, mut count: usize) -> String {
        match self {
            Data::String(text) => format!("\"{}\"", encode(text, ['"', '"'])),
            Data::ExpandString(text) => {
                format!("str({REG_EXPAND_SZ:x}):\"{}\"", encode(text, ['"', '"']))
            }
            Data::MultiString(items) => {
                let mut joined = String::new();
                for item in items {
                    joined.push_str(item);
                    joined.push('\0');
                }
                format!("str({REG_MULTI_SZ:x}):\"{}\"", encode(&joined, ['"', '"']))
            }
            Data::Dword(value) => format!("dword:{value:08x}"),
            Data::Binary { kind, bytes } => {
                let prefix = match *kind {
                    REG_BINARY => "hex:".to_owned(),
                    kind => format!("hex({kind:x}):"),
                };
                count += prefix.len();
                let mut out = prefix;
                for (index, byte) in bytes.iter().enumerate() {
                    out.push_str(&format!("{byte:02x}"));
                    count += 2;
                    if index + 1 < bytes.len() {
                        out.push(',');
                        count += 1;
                        if count > HEX_LINE {
                            out.push_str("\\\n  ");
                            count = 2;
                        }
                    }
                }
                out
            }
        }
    }
}
