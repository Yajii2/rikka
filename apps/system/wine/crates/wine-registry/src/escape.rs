const C_ESCAPES: &[u8; 32] = b".......abtnvfr.............e....";

pub(crate) fn encode(text: &str, specials: [char; 2]) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = String::with_capacity(units.len());
    for (index, &unit) in units.iter().enumerate() {
        let next = units.get(index + 1).copied();
        if unit > 127 {
            match next {
                Some(next) if next < 128 && (next as u8).is_ascii_hexdigit() => {
                    out.push_str(&format!("\\x{unit:04x}"));
                }
                _ => out.push_str(&format!("\\x{unit:x}")),
            }
            continue;
        }
        let byte = unit as u8;
        if byte < 32 {
            let escape = C_ESCAPES[usize::from(byte)];
            if escape != b'.' {
                out.push('\\');
                out.push(char::from(escape));
            } else if next.is_some_and(|next| (u16::from(b'0')..=u16::from(b'7')).contains(&next)) {
                out.push_str(&format!("\\{byte:03o}"));
            } else {
                out.push_str(&format!("\\{byte:o}"));
            }
            continue;
        }
        let ch = char::from(byte);
        if ch == '\\' || specials.contains(&ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub(crate) struct Decoded {
    pub(crate) text: String,
    pub(crate) used: usize,
}

pub(crate) fn decode_until(raw: &str, end: char) -> Option<Decoded> {
    let bytes = raw.as_bytes();
    let mut units: Vec<u16> = Vec::with_capacity(raw.len());
    let mut at = 0;
    while at < bytes.len() {
        let ch = raw[at..].chars().next()?;
        if ch == end {
            return Some(Decoded {
                text: String::from_utf16_lossy(&units),
                used: at + 1,
            });
        }
        if ch != '\\' {
            let mut buffer = [0_u16; 2];
            units.extend_from_slice(ch.encode_utf16(&mut buffer));
            at += ch.len_utf8();
            continue;
        }
        at += 1;
        let escaped = *bytes.get(at)?;
        match escaped {
            b'x' => {
                at += 1;
                let digits = bytes[at..]
                    .iter()
                    .take(4)
                    .take_while(|byte| byte.is_ascii_hexdigit())
                    .count();
                if digits == 0 {
                    units.push(u16::from(b'x'));
                    continue;
                }
                let value = u16::from_str_radix(&raw[at..at + digits], 16).ok()?;
                units.push(value);
                at += digits;
            }
            b'0'..=b'7' => {
                let digits = bytes[at..]
                    .iter()
                    .take(3)
                    .take_while(|byte| (b'0'..=b'7').contains(byte))
                    .count();
                let value = u16::from_str_radix(&raw[at..at + digits], 8).ok()?;
                units.push(value);
                at += digits;
            }
            other => {
                let unit = match C_ESCAPES.iter().position(|&known| known == other) {
                    Some(code) if other != b'.' => code as u16,
                    _ => {
                        let ch = raw[at..].chars().next()?;
                        let mut buffer = [0_u16; 2];
                        units.extend_from_slice(ch.encode_utf16(&mut buffer));
                        at += ch.len_utf8();
                        continue;
                    }
                };
                units.push(unit);
                at += 1;
            }
        }
    }
    None
}
