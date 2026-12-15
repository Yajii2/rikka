use crate::error::{Error, Result};
use crate::reader::{Reader, ansi};

const HEADER_SIZE: u32 = 0x4c;
const LINK_CLSID: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];
const HAS_ID_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
const HAS_NAME: u32 = 0x4;
const HAS_RELATIVE_PATH: u32 = 0x8;
const HAS_WORKING_DIR: u32 = 0x10;
const HAS_ARGUMENTS: u32 = 0x20;
const HAS_ICON_LOCATION: u32 = 0x40;
const IS_UNICODE: u32 = 0x80;
const FORCE_NO_LINK_INFO: u32 = 0x100;
const LOCAL_BASE_PATH: u32 = 0x1;
const UNICODE_OFFSETS: u32 = 0x24;
const ENVIRONMENT_BLOCK: u32 = 0xa000_0001;
const ICON_ENVIRONMENT_BLOCK: u32 = 0xa000_0007;
const ENVIRONMENT_BLOCK_SIZE: u32 = 0x314;
const ANSI_TARGET: usize = 260;
const DRIVE_ITEM: u8 = 0x20;
const FILE_ITEM: u8 = 0x30;
const ITEM_KIND: u8 = 0x70;
const FILE_NAME_AT: usize = 14;
const MOST_ITEMS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconLocation {
    pub path: String,
    pub index: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLink {
    pub target: Option<String>,
    pub relative_path: Option<String>,
    pub working_dir: Option<String>,
    pub arguments: Option<String>,
    pub description: Option<String>,
    pub icon: Option<IconLocation>,
}

impl ShellLink {
    pub fn parse(data: &[u8]) -> Result<ShellLink> {
        let reader = Reader::new(data);
        if reader.u32_at(0).map_err(|_| Error::Foreign)? != HEADER_SIZE
            || reader.bytes(4, 16).map_err(|_| Error::Foreign)? != LINK_CLSID
        {
            return Err(Error::Foreign);
        }
        let flags = reader.u32_at(0x14)?;
        let icon_index = reader.u32_at(0x38)? as i32;
        let mut at = HEADER_SIZE as usize;
        let mut from_items = None;
        if flags & HAS_ID_LIST != 0 {
            let size = usize::from(reader.u16_at(at)?);
            from_items = id_list_path(&reader, at + 2, size);
            at += 2 + size;
        }
        let mut from_info = None;
        if flags & HAS_LINK_INFO != 0 && flags & FORCE_NO_LINK_INFO == 0 {
            let size = reader.u32_at(at)? as usize;
            from_info = link_info_path(&reader, at)?;
            at += size;
        }
        let unicode = flags & IS_UNICODE != 0;
        let mut strings = [None, None, None, None, None];
        let present = [
            HAS_NAME,
            HAS_RELATIVE_PATH,
            HAS_WORKING_DIR,
            HAS_ARGUMENTS,
            HAS_ICON_LOCATION,
        ];
        for (slot, flag) in strings.iter_mut().zip(present) {
            if flags & flag == 0 {
                continue;
            }
            let count = usize::from(reader.u16_at(at)?);
            at += 2;
            let text = match unicode {
                true => {
                    let text = reader.unicode(at, count)?;
                    at += count * 2;
                    text
                }
                false => {
                    let text = ansi(reader.bytes(at, count)?);
                    at += count;
                    text
                }
            };
            let text = match text.split_once('\0') {
                Some((before, _)) => before.to_owned(),
                None => text,
            };
            *slot = Some(text).filter(|text| !text.is_empty());
        }
        let [
            description,
            relative_path,
            working_dir,
            arguments,
            icon_path,
        ] = strings;
        let mut from_environment = None;
        let mut icon_from_environment = None;
        while let Ok(size) = reader.u32_at(at) {
            if size < 8 {
                break;
            }
            let signature = reader.u32_at(at + 4)?;
            if size == ENVIRONMENT_BLOCK_SIZE {
                let target = reader
                    .unicode_z(at + 8 + ANSI_TARGET)
                    .ok()
                    .filter(|text| !text.is_empty())
                    .or_else(|| reader.ansi_z(at + 8).ok().filter(|text| !text.is_empty()));
                match signature {
                    ENVIRONMENT_BLOCK => from_environment = target,
                    ICON_ENVIRONMENT_BLOCK => icon_from_environment = target,
                    _ => {}
                }
            }
            at += size as usize;
        }
        let icon = icon_path
            .or(icon_from_environment)
            .map(|path| IconLocation {
                path,
                index: icon_index,
            });
        Ok(ShellLink {
            target: from_info.or(from_environment).or(from_items),
            relative_path,
            working_dir,
            arguments,
            description,
            icon,
        })
    }
}

fn link_info_path(reader: &Reader<'_>, at: usize) -> Result<Option<String>> {
    let header_size = reader.u32_at(at + 4)?;
    let flags = reader.u32_at(at + 8)?;
    if flags & LOCAL_BASE_PATH == 0 {
        return Ok(None);
    }
    let base_offset = reader.u32_at(at + 16)? as usize;
    let suffix_offset = reader.u32_at(at + 24)? as usize;
    if header_size >= UNICODE_OFFSETS {
        let base = reader.u32_at(at + 28)? as usize;
        let suffix = reader.u32_at(at + 32)? as usize;
        if base != 0 {
            let mut path = reader.unicode_z(at + base)?;
            if suffix != 0 {
                path.push_str(&reader.unicode_z(at + suffix)?);
            }
            return Ok(Some(path));
        }
    }
    let mut path = reader.ansi_z(at + base_offset)?;
    if suffix_offset != 0 {
        path.push_str(&reader.ansi_z(at + suffix_offset)?);
    }
    Ok(Some(path).filter(|path| !path.is_empty()))
}

fn id_list_path(reader: &Reader<'_>, start: usize, size: usize) -> Option<String> {
    let end = start.checked_add(size)?;
    let mut at = start;
    let mut path = String::new();
    for _ in 0..MOST_ITEMS {
        if at + 2 > end {
            break;
        }
        let item = usize::from(reader.u16_at(at).ok()?);
        if item == 0 {
            break;
        }
        let kind = *reader.bytes(at + 2, 1).ok()?.first()?;
        match kind & ITEM_KIND {
            DRIVE_ITEM => {
                path = reader.ansi_z(at + 3).ok()?;
                if !path.ends_with('\\') {
                    path.push('\\');
                }
            }
            FILE_ITEM if !path.is_empty() => {
                if !path.ends_with('\\') {
                    path.push('\\');
                }
                path.push_str(&reader.ansi_z(at + FILE_NAME_AT).ok()?);
            }
            _ => {}
        }
        at += item;
    }
    (path.len() > 3).then_some(path)
}
