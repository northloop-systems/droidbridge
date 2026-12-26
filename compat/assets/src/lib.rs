#![no_std]

//! An allocation-free cursor/lookup contract for explicitly supplied in-memory assets.
//! This module neither loads Android packages nor accesses the host filesystem.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidCatalog,
    NotFound,
    InvalidAccessMode,
    InvalidSeekOrigin,
    SeekOutOfRange,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessMode {
    Unknown,
    Random,
    Streaming,
    Buffer,
}

impl TryFrom<i32> for AccessMode {
    type Error = Error;

    fn try_from(value: i32) -> Result<Self, Error> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Random),
            2 => Ok(Self::Streaming),
            3 => Ok(Self::Buffer),
            _ => Err(Error::InvalidAccessMode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    Start,
    Current,
    End,
}

impl TryFrom<i32> for Origin {
    type Error = Error;

    fn try_from(value: i32) -> Result<Self, Error> {
        match value {
            0 => Ok(Self::Start),
            1 => Ok(Self::Current),
            2 => Ok(Self::End),
            _ => Err(Error::InvalidSeekOrigin),
        }
    }
}

pub struct AssetEntry<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

pub struct AssetCatalog<'a> {
    entries: &'a [AssetEntry<'a>],
}

impl<'a> AssetCatalog<'a> {
    /// Names must be unique, strictly sorted and relative within this catalog.
    /// Bytes remain borrowed; the catalog will not open or infer any file.
    pub fn new(entries: &'a [AssetEntry<'a>]) -> Result<Self, Error> {
        if entries.iter().any(|entry| !known_relative_name(entry.name))
            || entries.windows(2).any(|pair| pair[0].name >= pair[1].name)
        {
            return Err(Error::InvalidCatalog);
        }
        Ok(Self { entries })
    }

    pub fn open(&self, name: &str, mode: AccessMode) -> Result<AssetCursor<'a>, Error> {
        let index = self.entries.binary_search_by(|entry| entry.name.cmp(name))
            .map_err(|_| Error::NotFound)?;
        Ok(AssetCursor { bytes: self.entries[index].bytes, offset: 0, mode })
    }
}

fn known_relative_name(name: &str) -> bool {
    !name.contains(['\\', ':'])
        && !name.chars().any(char::is_control)
        && name.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

pub struct AssetCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
    mode: AccessMode,
}

impl<'a> AssetCursor<'a> {
    pub fn mode(&self) -> AccessMode {
        self.mode
    }

    pub fn position(&self) -> usize {
        self.offset
    }

    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    pub fn buffer(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn read(&mut self, dest: &mut [u8]) -> usize {
        let count = dest.len().min(self.remaining());
        let end = self.offset + count;
        dest[..count].copy_from_slice(&self.bytes[self.offset..end]);
        self.offset = end;
        count
    }

    pub fn seek(&mut self, delta: i64, origin: Origin) -> Result<i64, Error> {
        let base = match origin {
            Origin::Start => 0,
            Origin::Current => self.offset as i64,
            Origin::End => self.bytes.len() as i64,
        };
        let target = base.checked_add(delta).ok_or(Error::SeekOutOfRange)?;
        if target < 0 || target > self.bytes.len() as i64 {
            return Err(Error::SeekOutOfRange);
        }
        self.offset = target as usize;
        Ok(target)
    }
}
