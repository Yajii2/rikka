use crate::bytes::{slice, u16_at, u32_at};
use crate::error::{Error, Result};
use crate::icon::{self, IconChoice};
use crate::resources::{RT_GROUP_ICON, RT_VERSION, Resources};
use crate::version::{self, VersionStrings};

const DOS_MAGIC: &[u8; 2] = b"MZ";
const PE_MAGIC: &[u8; 4] = b"PE\0\0";
const NEW_HEADER_AT: usize = 0x3c;
const COFF_SIZE: usize = 20;
const SECTION_SIZE: usize = 40;
const PE32: u16 = 0x10b;
const PE32_PLUS: u16 = 0x20b;
const RESOURCE_DIRECTORY: usize = 2;

#[derive(Clone, Copy, Debug)]
struct Section {
    address: u32,
    size: u32,
    file_offset: u32,
    file_size: u32,
}

#[derive(Debug)]
pub struct Executable<'a> {
    data: &'a [u8],
    sections: Vec<Section>,
    resources: Option<(u32, u32)>,
}

impl<'a> Executable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Executable<'a>> {
        if !data.starts_with(DOS_MAGIC) {
            return Err(Error::NotExecutable);
        }
        let header = u32_at(data, NEW_HEADER_AT)? as usize;
        if slice(data, header, 4)? != PE_MAGIC {
            return Err(Error::NotExecutable);
        }
        let coff = header + 4;
        let section_count = usize::from(u16_at(data, coff + 2)?);
        let optional_size = usize::from(u16_at(data, coff + 16)?);
        let optional = coff + COFF_SIZE;
        let (count_at, directories_at) = match u16_at(data, optional)? {
            PE32 => (92, 96),
            PE32_PLUS => (108, 112),
            other => return Err(Error::OptionalHeader(other)),
        };
        let directory_count = u32_at(data, optional + count_at)? as usize;
        let resources = match directory_count > RESOURCE_DIRECTORY {
            true => {
                let entry = optional + directories_at + RESOURCE_DIRECTORY * 8;
                let address = u32_at(data, entry)?;
                let size = u32_at(data, entry + 4)?;
                (address != 0 && size != 0).then_some((address, size))
            }
            false => None,
        };
        let table = optional + optional_size;
        let sections = (0..section_count)
            .map(|index| {
                let at = table + index * SECTION_SIZE;
                Ok(Section {
                    size: u32_at(data, at + 8)?,
                    address: u32_at(data, at + 12)?,
                    file_size: u32_at(data, at + 16)?,
                    file_offset: u32_at(data, at + 20)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Executable {
            data,
            sections,
            resources,
        })
    }

    pub fn icon(&self, choice: IconChoice) -> Result<Option<Vec<u8>>> {
        let Some(resources) = self.resources()? else {
            return Ok(None);
        };
        let groups = resources.entries(RT_GROUP_ICON)?;
        let group = match choice {
            IconChoice::Index(index) => groups.get(index),
            IconChoice::Id(id) => groups.iter().find(|group| group.id == Some(id)),
        };
        match group {
            Some(group) => icon::assemble(&resources, &resources.data(group)?).map(Some),
            None => Ok(None),
        }
    }

    pub fn version_strings(&self) -> Result<Option<VersionStrings>> {
        let Some(resources) = self.resources()? else {
            return Ok(None);
        };
        match resources.entries(RT_VERSION)?.first() {
            Some(entry) => version::read(&resources.data(entry)?),
            None => Ok(None),
        }
    }

    fn resources(&self) -> Result<Option<Resources<'_>>> {
        let Some((address, size)) = self.resources else {
            return Ok(None);
        };
        let start = self.file_offset(address)?;
        let available = self.data.len().saturating_sub(start);
        let root = slice(self.data, start, (size as usize).min(available))?;
        Ok(Some(Resources::new(root, self)))
    }

    pub(crate) fn file_offset(&self, address: u32) -> Result<usize> {
        let section = self
            .sections
            .iter()
            .find(|section| {
                let extent = section.size.max(section.file_size);
                address >= section.address && address - section.address < extent
            })
            .ok_or(Error::Address(address))?;
        Ok((address - section.address) as usize + section.file_offset as usize)
    }

    pub(crate) fn bytes(&self) -> &'a [u8] {
        self.data
    }
}
