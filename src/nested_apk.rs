//! A seekable byte view of one exact APK member in a validated local archive.
//!
//! It verifies the original ZIP extent, raw Deflate end and member CRC before
//! reading any byte through the view. It does not itself verify APK signing,
//! signing identity across splits, the app manifest, or package ownership.

use crate::archive::{Archive, EntrySpan, MAX_PACKAGE_READ};
use crate::seekable_deflate::{seek_pos, DeflateView};
use crate::{invalid, is_apk_name, open_regular};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

/// Owns the already-open source descriptor and never materializes an expanded APK.
pub struct NestedApk {
    view: View,
    size: u64,
    compressed: u64,
}

enum View {
    Stored(StoredView<File>),
    Deflated(DeflateView<File>),
}

pub(crate) struct StoredView<R> {
    file: R,
    offset: u64,
    position: u64,
    len: u64,
}

impl<R: Read + Seek> StoredView<R> {
    pub(crate) fn verified(mut file: R, span: EntrySpan) -> io::Result<Self> {
        file.seek(SeekFrom::Start(span.offset))?;
        let mut remaining = span.size;
        let mut buffer = vec![0; 64 * 1024];
        let mut checksum = crc32fast::Hasher::new();
        while remaining != 0 {
            let cap = remaining.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..cap])?;
            checksum.update(&buffer[..cap]);
            remaining -= cap as u64;
        }
        if checksum.finalize() != span.crc {
            return Err(invalid("stored nested APK CRC does not match"));
        }
        Ok(Self { file, offset: span.offset, position: 0, len: span.size })
    }
}

impl<R: Read + Seek> Read for StoredView<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let count = buf.len().min((self.len - self.position) as usize);
        self.file.seek(SeekFrom::Start(self.offset + self.position))?;
        self.file.read_exact(&mut buf[..count])?;
        self.position += count as u64;
        Ok(count)
    }
}

impl<R: Read + Seek> Seek for StoredView<R> {
    fn seek(&mut self, seek: SeekFrom) -> io::Result<u64> {
        self.position = seek_pos(self.position, self.len, seek)?;
        Ok(self.position)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewBudget {
    pub checkpoints: usize,
    pub retained_payload_bytes: usize,
    pub expanded_disk_bytes: usize,
    pub replayed_bytes: u64,
}

impl NestedApk {
    /// Requires a stable app-owned source file. The caller is responsible for
    /// keeping the separately authorized input immutable for this view's lifetime.
    pub fn open(bundle: &Path, member: &str) -> io::Result<Self> {
        if !is_apk_name(member) {
            return Err(invalid("expected an exact nested APK member name"));
        }
        let file = open_regular(bundle)?;
        let len = file.metadata()?.len();
        let archive = Archive::open(file, len, MAX_PACKAGE_READ)?;
        let (file, span) = archive.into_entry(member)?;
        if span.size == 0 || span.compressed == 0 {
            return Err(invalid("nested APK has an empty extent"));
        }

        let view = if span.deflated {
            View::Deflated(DeflateView::verified(file, span.offset, span.compressed, span.size, span.crc)?)
        } else {
            View::Stored(StoredView::verified(file, span)?)
        };
        Ok(Self { view, size: span.size, compressed: span.compressed })
    }

    pub fn len(&self) -> u64 { self.size }
    pub fn is_empty(&self) -> bool { self.size == 0 }
    pub fn compressed_len(&self) -> u64 { self.compressed }
    pub fn budget(&self) -> ViewBudget {
        let (checkpoints, retained_payload_bytes, replayed_bytes) = match &self.view {
            View::Stored(_) => (0, 0, 0),
            View::Deflated(view) => (view.checkpoints(), view.retained_bytes(), view.replayed_bytes()),
        };
        ViewBudget { checkpoints, retained_payload_bytes, expanded_disk_bytes: 0, replayed_bytes }
    }
}

impl Read for NestedApk {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.view {
            View::Stored(view) => view.read(buf),
            View::Deflated(view) => view.read(buf),
        }
    }
}

impl Seek for NestedApk {
    fn seek(&mut self, seek: SeekFrom) -> io::Result<u64> {
        match &mut self.view {
            View::Stored(view) => view.seek(seek),
            View::Deflated(view) => view.seek(seek),
        }
    }
}
