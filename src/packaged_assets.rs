//! Read-only local APK asset stream used after package installer signature checks.
//! No host-filesystem lookup, merge overrides, or APK extraction.
use crate::{
    archive::{Archive, EntrySpan, MAX_PACKAGE_READ},
    invalid,
    nested_apk::StoredView,
    seekable_deflate::{seek_pos, DeflateView},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Seek, SeekFrom},
    sync::{Arc, Mutex},
};

const PREFIX: &str = "assets/";
const MAX_PATH: usize = 1017;
const MAX_PATH_PARTS: usize = 32;
const MAX_ASSET_ENTRIES: usize = 16_384;
const MAX_INDEX_WORK: usize = 8 * 1024 * 1024;
const MAX_SPLITS: usize = 8;
const MAX_BULK_READ: usize = 128 * 1024;

/// Admits an explicitly verified base/split set without guessing overlay precedence.
pub struct AssetSet<R> {
    archives: Vec<AssetArchive<R>>,
}

pub struct AssetArchive<R> {
    source: Arc<Mutex<R>>,
    archive_len: u64,
    files: BTreeMap<String, EntrySpan>,
    dirs: BTreeMap<String, BTreeSet<String>>,
}

/// One bounded independently seekable asset cursor. This is not a host file descriptor.
pub struct AssetFile<R> {
    len: u64,
    view: AssetView<R>,
}

enum AssetView<R> {
    Stored(StoredView<Shared<R>>),
    Deflated(DeflateView<Shared<R>>),
}

struct Shared<R> {
    source: Arc<Mutex<R>>,
    len: u64,
    cursor: u64,
}

impl<R: Read + Seek> Read for Shared<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if bytes.is_empty() || self.cursor >= self.len {
            return Ok(0);
        }
        let mut src = self.source.lock().map_err(|_| io::Error::other("APK asset source lock failed"))?;
        src.seek(SeekFrom::Start(self.cursor))?;
        let cap = bytes.len().min((self.len - self.cursor) as usize);
        let count = src.read(&mut bytes[..cap])?;
        self.cursor += count as u64;
        Ok(count)
    }
}

impl<R: Read + Seek> Seek for Shared<R> {
    fn seek(&mut self, seek: SeekFrom) -> io::Result<u64> {
        self.cursor = seek_pos(self.cursor, self.len, seek)?;
        Ok(self.cursor)
    }
}

fn relative(path: &str) -> io::Result<()> {
    if path.len() > MAX_PATH || path.contains(['\\', ':']) || path.chars().any(char::is_control)
        || path.split('/').count() > MAX_PATH_PARTS || path.split('/').any(|piece| piece.is_empty() || piece == "." || piece == "..")
    {
        return Err(invalid("invalid relative APK asset path"));
    }
    Ok(())
}

impl<R: Read + Seek> AssetArchive<R> {
    /// Caller must own verification of the exact stable APK view and applicable
    /// split identity. This method parses its ZIP/asset index, not its signature.
    pub fn from_verified_view(source: R, archive_len: u64) -> io::Result<Self> {
        let archive = Archive::open(source, archive_len, MAX_PACKAGE_READ)?;
        let (source, entries) = archive.into_parts();
        let mut files = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        dirs.insert(String::new(), BTreeSet::new());
        let mut count = 0;
        let mut index_work = 0;
        for entry in entries {
            let Some(asset) = entry.name.strip_prefix(PREFIX) else { continue; };
            if asset.is_empty() && entry.directory {
                continue;
            }
            let asset = if entry.directory { asset.strip_suffix('/').unwrap_or(asset) } else { asset };
            relative(asset)?;
            count += 1;
            if count > MAX_ASSET_ENTRIES { return Err(invalid("APK asset count exceeds bounds")); }
            index_work += asset.len();
            // Each directory lists its direct children. Explicit zero-content
            // directories remain present, and the package root is the empty string.
            let mut parent = String::new();
            let mut names = asset.split('/').peekable();
            while let Some(name) = names.next() {
                index_work += parent.len() + name.len() + 1;
                if index_work > MAX_INDEX_WORK { return Err(invalid("APK asset path index exceeds bounds")); }
                dirs.entry(parent.clone()).or_default().insert(name.to_owned());
                if !parent.is_empty() { parent.push('/'); }
                parent.push_str(name);
                if names.peek().is_none() && entry.directory { dirs.entry(parent.clone()).or_default(); }
            }
            if !entry.directory {
                files.insert(asset.to_owned(), entry.span());
            }
        }
        Ok(Self { source: Arc::new(Mutex::new(source)), archive_len, files, dirs })
    }

    /// Android directory listing; child names only, deterministic lexicographic order.
    pub fn list(&self, directory: &str) -> io::Result<Vec<String>> {
        if !directory.is_empty() { relative(directory)?; }
        self.dirs.get(directory).map(|values| values.iter().cloned().collect())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such APK asset directory"))
    }

    pub fn file_count(&self) -> usize { self.files.len() }

    /// Cost metadata for a trusted supervisor; does not read payload bytes.
    pub fn file_profile(&self, path: &str) -> io::Result<(u64, u64)> {
        relative(path)?;
        self.files.get(path).map(|span| (span.size, span.compressed))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such APK asset"))
    }

    /// Internal accounting for the supervisor; never exposes APK bytes.
    pub fn observe_source<T>(&self, inspect: impl FnOnce(&R) -> T) -> io::Result<T> {
        let source = self.source.lock().map_err(|_| io::Error::other("APK asset source lock failed"))?;
        Ok(inspect(&source))
    }

    /// CRC-validate this asset with bounded memory. No archive bytes are materialized to disk.
    pub fn open(&self, path: &str) -> io::Result<AssetFile<R>> {
        relative(path)?;
        let span = *self.files.get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such APK asset"))?;
        let source = Shared { source: self.source.clone(), len: self.archive_len, cursor: 0 };
        let view = if span.deflated {
            AssetView::Deflated(DeflateView::verified(source, span.offset, span.compressed, span.size, span.crc)?)
        } else {
            AssetView::Stored(StoredView::verified(source, span)?)
        };
        Ok(AssetFile { len: span.size, view })
    }
}

impl<R: Read + Seek> AssetSet<R> {
    /// All archives must have been separately signed, identity-checked and
    /// selected for the same install. No implicit overlays or package mounts.
    pub fn new(archives: Vec<AssetArchive<R>>) -> io::Result<Self> {
        if archives.is_empty() || archives.len() > MAX_SPLITS {
            return Err(invalid("verified asset archive count exceeds bounds"));
        }
        let mut files = BTreeSet::new();
        let mut dirs = BTreeSet::new();
        for archive in &archives {
            for file in archive.files.keys() {
                if dirs.contains(file.as_str()) || !files.insert(file.as_str()) {
                    return Err(invalid("conflicting asset path across signed splits"));
                }
            }
            for dir in archive.dirs.keys() {
                if files.contains(dir.as_str()) {
                    return Err(invalid("asset file and directory conflict across signed splits"));
                }
                dirs.insert(dir.as_str());
            }
        }
        Ok(Self { archives })
    }

    pub fn list(&self, directory: &str) -> io::Result<Vec<String>> {
        let mut children = BTreeSet::new();
        let mut found = false;
        for archive in &self.archives {
            match archive.list(directory) {
                Ok(names) => {
                    found = true;
                    children.extend(names);
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        if !found { return Err(io::Error::new(io::ErrorKind::NotFound, "no such installed APK asset directory")); }
        Ok(children.into_iter().collect())
    }

    pub fn open(&self, path: &str) -> io::Result<AssetFile<R>> {
        relative(path)?;
        self.archives.iter().find(|archive| archive.files.contains_key(path))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such asset in verified APK set"))?.open(path)
    }
}

impl<R: Read + Seek> AssetFile<R> {
    pub fn len(&self) -> u64 { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }

    pub fn replayed_bytes(&self) -> u64 {
        match &self.view {
            AssetView::Stored(_) => 0,
            AssetView::Deflated(view) => view.replayed_bytes(),
        }
    }

    /// Read at most one bounded broker request. Zero means conservative EOF here;
    /// Android's Java InputStream adapter maps a nonempty EOF read to -1.
    pub fn read_at(&mut self, offset: u64, output: &mut [u8]) -> io::Result<usize> {
        if offset > self.len || output.len() > MAX_BULK_READ {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "APK asset read exceeds bounds"));
        }
        if output.is_empty() || offset == self.len { return Ok(0); }
        let cap = output.len().min((self.len - offset) as usize);
        match &mut self.view {
            AssetView::Stored(view) => {
                view.seek(SeekFrom::Start(offset))?;
                view.read(&mut output[..cap])
            }
            AssetView::Deflated(view) => {
                view.seek(SeekFrom::Start(offset))?;
                view.read(&mut output[..cap])
            }
        }
    }
}
