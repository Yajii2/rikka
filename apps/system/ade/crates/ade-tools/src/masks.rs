use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use base64::Engine;
use base64::engine::GeneralPurpose;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use memchr::memmem;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use rikka_agent::Reply;
use rikka_llm::Value;
use zeroize::Zeroizing;

use crate::secret::Secret;

const SHORTEST_VARIANT: usize = 8;

const BASE64_ALIGNMENTS: usize = 3;

const ENGINES: [GeneralPurpose; 2] = [STANDARD_NO_PAD, URL_SAFE_NO_PAD];

const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Clone, Default)]
pub struct Masks {
    patterns: Arc<[Pattern]>,
}

struct Pattern {
    needle: Zeroizing<Vec<u8>>,
    shown: Arc<str>,
}

impl Masks {
    #[must_use]
    pub fn new<'a>(secrets: impl IntoIterator<Item = (&'a str, &'a Secret)>) -> Masks {
        let mut patterns: Vec<Pattern> = Vec::new();
        for (label, secret) in secrets {
            if secret.is_empty() {
                continue;
            }
            let shown: Arc<str> = Arc::from(format!("[secret {label}]"));
            for needle in variants(secret.expose()) {
                if patterns.iter().all(|known| *known.needle != *needle) {
                    patterns.push(Pattern {
                        needle,
                        shown: Arc::clone(&shown),
                    });
                }
            }
        }
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.needle.len()));
        Masks {
            patterns: patterns.into(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    #[must_use]
    pub fn mask<'t>(&self, text: &'t str) -> Cow<'t, str> {
        if self.is_empty() {
            return Cow::Borrowed(text);
        }
        let (masked, _) = self.masked(text.as_bytes(), text.len());
        match masked.len() == text.len() && masked == text.as_bytes() {
            true => Cow::Borrowed(text),
            false => Cow::Owned(String::from_utf8_lossy(&masked).into_owned()),
        }
    }

    #[must_use]
    pub fn mask_reply(&self, reply: Reply) -> Reply {
        if self.is_empty() {
            return reply;
        }
        reply
            .map_text(|text| self.mask(&text).into_owned())
            .map_detail(|detail| self.mask_value(detail))
    }

    #[must_use]
    pub(crate) fn masking(&self) -> Masking {
        Masking {
            masks: self.clone(),
            held: Vec::new(),
        }
    }

    fn mask_value(&self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.mask(&text).into_owned()),
            Value::Array(items) => Value::Array(
                items
                    .into_iter()
                    .map(|item| self.mask_value(item))
                    .collect(),
            ),
            Value::Object(fields) => Value::Object(
                fields
                    .into_iter()
                    .map(|(key, field)| (key, self.mask_value(field)))
                    .collect(),
            ),
            other => other,
        }
    }

    fn unfinished(&self, held: &[u8]) -> usize {
        self.patterns
            .iter()
            .filter_map(|pattern| {
                let longest = (pattern.needle.len() - 1).min(held.len());
                (1..=longest)
                    .rev()
                    .find(|started| held.ends_with(&pattern.needle[..*started]))
            })
            .max()
            .unwrap_or(0)
    }

    fn masked(&self, bytes: &[u8], settled: usize) -> (Vec<u8>, usize) {
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while at < settled {
            let next = self
                .patterns
                .iter()
                .filter_map(|pattern| {
                    memmem::find(&bytes[at..], &pattern.needle).map(|found| (at + found, pattern))
                })
                .min_by_key(|(start, pattern)| (*start, std::cmp::Reverse(pattern.needle.len())));
            match next {
                Some((start, pattern)) if start < settled => {
                    out.extend_from_slice(&bytes[at..start]);
                    out.extend_from_slice(pattern.shown.as_bytes());
                    at = start + pattern.needle.len();
                }
                _ => {
                    out.extend_from_slice(&bytes[at..settled]);
                    at = settled;
                }
            }
        }
        (out, at)
    }
}

impl fmt::Debug for Masks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Masks")
            .field("patterns", &self.patterns.len())
            .finish()
    }
}

#[derive(Debug)]
pub(crate) struct Masking {
    masks: Masks,
    held: Vec<u8>,
}

impl Masking {
    pub(crate) fn push<'b>(&mut self, bytes: &'b [u8]) -> Cow<'b, [u8]> {
        if self.masks.is_empty() {
            return Cow::Borrowed(bytes);
        }
        self.held.extend_from_slice(bytes);
        let settled = self.held.len() - self.masks.unfinished(&self.held);
        let (out, consumed) = self.masks.masked(&self.held, settled);
        self.held.drain(..consumed);
        Cow::Owned(out)
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.masks.masked(&self.held, self.held.len()).0
    }
}

fn variants(value: &str) -> Vec<Zeroizing<Vec<u8>>> {
    let raw = value.as_bytes();
    let mut encoded: Vec<Vec<u8>> = vec![
        json_escaped(value).into_bytes(),
        utf8_percent_encode(value, NON_ALPHANUMERIC)
            .to_string()
            .into_bytes(),
        utf8_percent_encode(value, URI_COMPONENT)
            .to_string()
            .into_bytes(),
        rikka_types::hex::encode(raw).into_bytes(),
        rikka_types::hex::encode(raw)
            .to_ascii_uppercase()
            .into_bytes(),
    ];
    for engine in &ENGINES {
        for shift in 0..BASE64_ALIGNMENTS {
            encoded.extend(aligned_base64(engine, raw, shift));
        }
    }

    let mut variants = vec![Zeroizing::new(raw.to_vec())];
    for variant in encoded {
        if variant.len() >= SHORTEST_VARIANT && variant != raw {
            variants.push(Zeroizing::new(variant));
        }
    }
    variants
}

fn json_escaped(value: &str) -> String {
    let quoted = serde_json::to_string(value).unwrap_or_default();
    quoted
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or_default()
        .to_owned()
}

fn aligned_base64(engine: &GeneralPurpose, raw: &[u8], shift: usize) -> Option<Vec<u8>> {
    let mut shifted = Zeroizing::new(vec![0u8; shift]);
    shifted.extend_from_slice(raw);
    let encoded = Zeroizing::new(engine.encode(shifted.as_slice()));
    let first = (4 * shift).div_ceil(3);
    let end = (4 * (shift + raw.len())) / 3;
    encoded
        .get(first..end)
        .map(|inner| inner.as_bytes().to_vec())
}
