use crate::bytes::{align4, u16_at};
use crate::error::{Error, Result};

const HEADER: usize = 6;
const MOST_STRINGS: usize = 64;
const ENGLISH: &str = "0409";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionStrings {
    pub product_name: Option<String>,
    pub file_description: Option<String>,
    pub company_name: Option<String>,
    pub product_version: Option<String>,
}

struct Block<'a> {
    key: String,
    value: &'a [u8],
    children: &'a [u8],
}

fn block(data: &[u8]) -> Result<(Block<'_>, usize)> {
    let length = usize::from(u16_at(data, 0)?);
    let value_length = usize::from(u16_at(data, 2)?);
    let text = u16_at(data, 4)? == 1;
    if length < HEADER || length > data.len() {
        return Err(Error::Truncated);
    }
    let data = &data[..length];
    let mut at = HEADER;
    let mut key = Vec::new();
    loop {
        let unit = u16_at(data, at)?;
        at += 2;
        if unit == 0 {
            break;
        }
        key.push(unit);
    }
    at = align4(at);
    let value_bytes = match text {
        true => value_length * 2,
        false => value_length,
    };
    let value_end = (at + value_bytes).min(length);
    let value = data.get(at.min(length)..value_end).unwrap_or_default();
    let children_start = align4(value_end).min(length);
    Ok((
        Block {
            key: String::from_utf16_lossy(&key),
            value,
            children: &data[children_start..],
        },
        align4(length),
    ))
}

fn children(data: &[u8]) -> Result<Vec<Block<'_>>> {
    let mut found = Vec::new();
    let mut rest = data;
    while rest.len() >= HEADER {
        let (child, used) = block(rest)?;
        found.push(child);
        rest = rest.get(used..).unwrap_or_default();
    }
    Ok(found)
}

fn text_of(value: &[u8]) -> String {
    let units: Vec<u16> = value
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units).trim().to_owned()
}

pub(crate) fn read(data: &[u8]) -> Result<Option<VersionStrings>> {
    let (root, _) = block(data)?;
    if root.key != "VS_VERSION_INFO" {
        return Ok(None);
    }
    let tables: Vec<Block<'_>> = children(root.children)?
        .into_iter()
        .filter(|child| child.key == "StringFileInfo")
        .map(|info| children(info.children))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let table = tables
        .iter()
        .find(|table| {
            table
                .key
                .get(..4)
                .is_some_and(|language| language.eq_ignore_ascii_case(ENGLISH))
        })
        .or_else(|| tables.first());
    let Some(table) = table else {
        return Ok(None);
    };
    let mut strings = VersionStrings::default();
    for entry in children(table.children)?.into_iter().take(MOST_STRINGS) {
        let value = Some(text_of(entry.value)).filter(|value| !value.is_empty());
        match entry.key.as_str() {
            "ProductName" => strings.product_name = value,
            "FileDescription" => strings.file_description = value,
            "CompanyName" => strings.company_name = value,
            "ProductVersion" => strings.product_version = value,
            _ => {}
        }
    }
    Ok(Some(strings))
}
