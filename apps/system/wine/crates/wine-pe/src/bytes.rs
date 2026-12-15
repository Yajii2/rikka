use crate::error::{Error, Result};

pub(crate) fn slice(data: &[u8], offset: usize, length: usize) -> Result<&[u8]> {
    let end = offset.checked_add(length).ok_or(Error::Truncated)?;
    data.get(offset..end).ok_or(Error::Truncated)
}

pub(crate) fn u16_at(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = slice(data, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = slice(data, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub(crate) fn align4(offset: usize) -> usize {
    offset.next_multiple_of(4)
}
