use crate::error::{Error, Result};

pub(crate) struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Reader<'a> {
        Reader { data }
    }

    pub(crate) fn bytes(&self, offset: usize, length: usize) -> Result<&'a [u8]> {
        let end = offset.checked_add(length).ok_or(Error::Truncated)?;
        self.data.get(offset..end).ok_or(Error::Truncated)
    }

    pub(crate) fn u16_at(&self, offset: usize) -> Result<u16> {
        let bytes = self.bytes(offset, 2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub(crate) fn u32_at(&self, offset: usize) -> Result<u32> {
        let bytes = self.bytes(offset, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub(crate) fn ansi_z(&self, offset: usize) -> Result<String> {
        let rest = self.data.get(offset..).ok_or(Error::Truncated)?;
        let end = rest
            .iter()
            .position(|&byte| byte == 0)
            .ok_or(Error::Truncated)?;
        Ok(ansi(&rest[..end]))
    }

    pub(crate) fn unicode_z(&self, offset: usize) -> Result<String> {
        let rest = self.data.get(offset..).ok_or(Error::Truncated)?;
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|&unit| unit != 0)
            .collect();
        if units.len() * 2 + 2 > rest.len() {
            return Err(Error::Truncated);
        }
        Ok(String::from_utf16_lossy(&units))
    }

    pub(crate) fn unicode(&self, offset: usize, units: usize) -> Result<String> {
        let bytes = self.bytes(offset, units * 2)?;
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        Ok(String::from_utf16_lossy(&units))
    }
}

pub(crate) fn ansi(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
    }
}
