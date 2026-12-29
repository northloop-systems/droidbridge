use crate::invalid;
use std::{
    collections::BTreeMap,
    io::{self, Read, Seek, SeekFrom},
};

use flate2::{read::DeflateDecoder, Decompress, FlushDecompress, Status};

const MAX_CENTRAL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 32_768;
const MAX_NAME_BYTES: usize = 1024;
const END_HEADER: usize = 22;
const MAX_END_SCAN: usize = END_HEADER + u16::MAX as usize;
const CENTRAL_HEADER: usize = 46;
const LOCAL_HEADER: usize = 30;
const DESCRIPTOR: u16 = 8;

pub(crate) const MAX_PACKAGE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub(crate) const MAX_PACKAGE_READ: u64 = 192 * 1024 * 1024;
pub(crate) const MAX_INNER_READ: u64 = 32 * 1024 * 1024;

fn le16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

struct Directory {
    start: u64,
    end: u64,
    entries: usize,
}

// Parse only the unique terminal classic EOCD. Never scan earlier records for fallback.
fn directory<R: Read + Seek>(reader: &mut R, length: u64) -> io::Result<Directory> {
    if !(END_HEADER as u64..=MAX_PACKAGE_BYTES).contains(&length) {
        return Err(invalid("archive length outside supported bounds"));
    }
    let size = length.min(MAX_END_SCAN as u64);
    reader.seek(SeekFrom::Start(length - size))?;
    let mut tail = vec![0; size as usize];
    reader.read_exact(&mut tail)?;
    let mut endings = tail.windows(END_HEADER).enumerate().filter(|(i, h)| {
        h.starts_with(b"PK\x05\x06") && i + END_HEADER + usize::from(le16(&h[20..])) == tail.len()
    });
    let (index, end) = endings
        .next()
        .ok_or_else(|| invalid("missing classic ZIP end record"))?;
    if endings.next().is_some() || le16(&end[4..]) != 0 || le16(&end[6..]) != 0 {
        return Err(invalid("ambiguous or multi-volume ZIP archive"));
    }
    let entries = usize::from(le16(&end[10..]));
    let central_size = u64::from(le32(&end[12..]));
    let central_start = u64::from(le32(&end[16..]));
    let end_position = length - size + index as u64;
    if entries == 0
        || entries > MAX_ENTRIES
        || entries != usize::from(le16(&end[8..]))
        || central_size < (CENTRAL_HEADER * entries) as u64
        || central_size > MAX_CENTRAL_BYTES
        || central_start.checked_add(central_size) != Some(end_position)
    {
        return Err(invalid("unsupported ZIP directory size, count or position"));
    }
    Ok(Directory { start: central_start, end: end_position, entries })
}

/// Android's build tools fill unused space at the start with a local entry that has no
/// name and no data. Anything else there could make the file something other than a ZIP.
fn is_filler<R: Read + Seek>(reader: &mut R, end: u64) -> io::Result<bool> {
    if end < LOCAL_HEADER as u64 {
        return Ok(false);
    }
    let mut header = [0; LOCAL_HEADER];
    read_at(reader, 0, &mut header)?;
    Ok(header.starts_with(b"PK\x03\x04")
        && header[18..28] == [0; 10]
        && LOCAL_HEADER as u64 + u64::from(le16(&header[28..])) == end)
}

struct Budget<R> {
    inner: R,
    remaining: u64,
}

impl<R: Read> Read for Budget<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if self.remaining == 0 {
            return Err(invalid("archive I/O budget exceeded"));
        }
        let capped = buffer.len().min(self.remaining as usize);
        let count = self.inner.read(&mut buffer[..capped])?;
        self.remaining -= count as u64;
        Ok(count)
    }
}

impl<R: Seek> Seek for Budget<R> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.inner.seek(position)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) compressed: u64,
    pub(crate) directory: bool,
    offset: u64,
    crc: u32,
    pub(crate) deflated: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct EntrySpan {
    pub(crate) offset: u64,
    pub(crate) size: u64,
    pub(crate) compressed: u64,
    pub(crate) crc: u32,
    pub(crate) deflated: bool,
}

impl Entry {
    pub(crate) fn span(&self) -> EntrySpan {
        EntrySpan {
            offset: self.offset,
            size: self.size,
            compressed: self.compressed,
            crc: self.crc,
            deflated: self.deflated,
        }
    }
}

pub(crate) struct Archive<R> {
    reader: Budget<R>,
    pub(crate) entries: Vec<Entry>,
}

fn valid_name(raw: &[u8]) -> io::Result<&str> {
    let name = std::str::from_utf8(raw).map_err(|_| invalid("non-UTF-8 ZIP entry path"))?;
    let path = name.strip_suffix('/').unwrap_or(name);
    if name.contains(['\\', ':'])
        || name.chars().any(char::is_control)
        || path.split('/').any(|p| p.is_empty() || p == "." || p == "..")
    {
        return Err(invalid("unsafe ZIP entry path"));
    }
    Ok(name)
}

fn read_at<R: Read + Seek>(reader: &mut R, offset: u64, bytes: &mut [u8]) -> io::Result<()> {
    reader.seek(SeekFrom::Start(offset))?;
    reader.read_exact(bytes)
}

// Most extra data is opaque (e.g. timestamps or Android alignment). Refuse
// alternate paths, ZIP64 and AES variants rather than interpret a different archive.
fn extra_is_supported(mut field: &[u8]) -> io::Result<()> {
    while field.len() >= 4 {
        if matches!(le16(field), 0x0001 | 0x7075 | 0x9901) {
            return Err(invalid("ZIP64, alternate Unicode path, or AES extra field"));
        }
        let size = 4 + usize::from(le16(&field[2..]));
        field = field.get(size..).ok_or_else(|| invalid("ZIP extra field exceeds declared extent"))?;
    }
    // Some APK tooling uses a few zero bytes as local alignment padding.
    if field.iter().any(|&byte| byte != 0) {
        return Err(invalid("truncated ZIP extra field"));
    }
    Ok(())
}

fn descriptor_len<R: Read + Seek>(
    reader: &mut R,
    offset: u64,
    boundary: u64,
    expected: [u32; 3],
) -> io::Result<u64> {
    let mut bytes = [0; 16];
    let count = (boundary - offset).min(bytes.len() as u64) as usize;
    if count < 12 {
        return Err(invalid("missing ZIP data descriptor"));
    }
    read_at(reader, offset, &mut bytes[..count])?;
    let matches = |at: usize| {
        expected.into_iter().enumerate()
            .all(|(i, value)| le32(&bytes[at + i * 4..]) == value)
    };
    let signature = bytes.starts_with(b"PK\x07\x08");
    match (matches(0), count >= 16 && signature && matches(4)) {
        (true, false) => Ok(12),
        (false, true) => Ok(16),
        _ => Err(invalid("invalid or ambiguous ZIP data descriptor")),
    }
}

impl<R: Read + Seek> Archive<R> {
    pub(crate) fn open(inner: R, length: u64, read_budget: u64) -> io::Result<Self> {
        let mut reader = Budget { inner, remaining: read_budget };
        let dir = directory(&mut reader, length)?;
        let mut entries = Vec::with_capacity(dir.entries);
        let mut occupied = Vec::with_capacity(dir.entries);
        let mut names = BTreeMap::new();
        let mut central = dir.start;
        let mut raw_name = [0; MAX_NAME_BYTES];
        let mut local_name = [0; MAX_NAME_BYTES];
        let mut extra = vec![0; usize::from(u16::MAX)];
        for _ in 0..dir.entries {
            if central + CENTRAL_HEADER as u64 > dir.end {
                return Err(invalid("ZIP central header exceeds declared directory"));
            }
            let mut h = [0; CENTRAL_HEADER];
            read_at(&mut reader, central, &mut h)?;
            if !h.starts_with(b"PK\x01\x02") || le16(&h[34..]) != 0 {
                return Err(invalid("invalid or multi-volume ZIP central header"));
            }
            let flags = le16(&h[8..]);
            let method = le16(&h[10..]);
            if !matches!(method, 0 | 8) {
                return Err(invalid("unsupported ZIP compression method"));
            }
            let allowed = 0x800 | DESCRIPTOR | if method == 8 { 6 } else { 0 };
            if flags & !allowed != 0 {
                return Err(invalid("encrypted ZIP or unsupported ZIP flags"));
            }
            let checks = [le32(&h[16..]), le32(&h[20..]), le32(&h[24..])];
            let [crc, compressed, size] = checks;
            let name_len = usize::from(le16(&h[28..]));
            let file_start = u64::from(le32(&h[42..]));
            let name_at = central + CENTRAL_HEADER as u64;
            let central_extra = le16(&h[30..]);
            central = name_at + name_len as u64 + u64::from(central_extra) + u64::from(le16(&h[32..]));
            if !(1..=MAX_NAME_BYTES).contains(&name_len) || central > dir.end {
                return Err(invalid("invalid ZIP entry name or central extent"));
            }
            read_at(&mut reader, name_at, &mut raw_name[..name_len])?;
            let name = valid_name(&raw_name[..name_len])?;
            let central_extra = &mut extra[..usize::from(central_extra)];
            read_at(&mut reader, name_at + name_len as u64, central_extra)?;
            extra_is_supported(central_extra)?;
            let directory = name.ends_with('/');
            if names.insert(name.trim_end_matches('/').to_owned(), directory).is_some() {
                return Err(invalid("duplicate ZIP entry name"));
            }
            let kind = (le32(&h[38..]) >> 16) & 0o170000;
            let expected_kind = if directory { 0o040000 } else { 0o100000 };
            if kind != 0 && kind != expected_kind {
                return Err(invalid("symlink ZIP entry or inconsistent/special ZIP type"));
            }
            if u64::from(size) > MAX_PACKAGE_BYTES
                || (directory && size != 0)
                || (method == 0 && size != compressed)
            {
                return Err(invalid("inconsistent or oversized ZIP entry"));
            }

            let local_name_at = file_start + LOCAL_HEADER as u64;
            if local_name_at + name_len as u64 > dir.start {
                return Err(invalid("ZIP local header reaches beyond file data"));
            }
            let mut local = [0; LOCAL_HEADER];
            read_at(&mut reader, file_start, &mut local)?;
            if !local.starts_with(b"PK\x03\x04")
                || le16(&local[6..]) != flags
                || le16(&local[8..]) != method
                || usize::from(le16(&local[26..])) != name_len
            {
                return Err(invalid("local ZIP header disagrees with central entry"));
            }
            let descriptor = flags & DESCRIPTOR != 0;
            let local_checks = [le32(&local[14..]), le32(&local[18..]), le32(&local[22..])];
            if !local_checks.into_iter().zip(checks).all(|(a, b)| a == b || descriptor && a == 0) {
                return Err(invalid("local ZIP CRC or sizes disagree with central entry"));
            }
            read_at(&mut reader, local_name_at, &mut local_name[..name_len])?;
            if local_name[..name_len] != raw_name[..name_len] {
                return Err(invalid("local ZIP name disagrees with central entry"));
            }
            let local_extra = le16(&local[28..]);
            let local_extra_at = local_name_at + name_len as u64;
            let offset = local_extra_at + u64::from(local_extra);
            let mut finish = offset + u64::from(compressed);
            if finish > dir.start {
                return Err(invalid("ZIP entry extent reaches beyond file data"));
            }
            let local_extra = &mut extra[..usize::from(local_extra)];
            read_at(&mut reader, local_extra_at, local_extra)?;
            extra_is_supported(local_extra)?;
            if descriptor {
                finish += descriptor_len(&mut reader, finish, dir.start, checks)?;
            }
            occupied.push((file_start, finish));
            entries.push(Entry {
                name: name.to_owned(),
                size: size.into(),
                compressed: compressed.into(),
                directory,
                offset,
                crc,
                deflated: method == 8,
            });
        }
        for (name, &is_directory) in &names {
            if !is_directory {
                let prefix = format!("{name}/");
                if names.range(prefix.clone()..).next()
                    .is_some_and(|(candidate, _)| candidate.starts_with(&prefix))
                {
                    return Err(invalid("ZIP entry uses a file as its parent directory"));
                }
            }
        }
        if central != dir.end {
            return Err(invalid("ZIP central entry count or size does not match records"));
        }
        occupied.sort_unstable();
        let first = occupied.first().map_or(0, |entry| entry.0);
        if first != 0 && !is_filler(&mut reader, first)? {
            return Err(invalid("prefixed ZIP archive is not supported"));
        }
        if occupied.windows(2).any(|w| w[0].1 > w[1].0) {
            return Err(invalid("overlapping ZIP entries"));
        }
        Ok(Self { reader, entries })
    }

        pub(crate) fn into_entry(self, path: &str) -> io::Result<(R, EntrySpan)> {
        let entry = self.entries.iter().find(|entry| !entry.directory && entry.name == path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "exact APK member not found"))?;
        Ok((self.reader.inner, entry.span()))
    }

        pub(crate) fn into_parts(self) -> (R, Vec<Entry>) {
        (self.reader.inner, self.entries)
    }

    pub(crate) fn prefix<const N: usize>(&mut self, entry: &Entry) -> io::Result<[u8; N]> {
        if entry.size < N as u64 {
            return Err(invalid("native library shorter than its required ELF prefix"));
        }
        self.reader.seek(SeekFrom::Start(entry.offset))?;
        let input = (&mut self.reader).take(entry.compressed);
        let mut bytes = [0; N];
        if entry.deflated {
            DeflateDecoder::new(input).read_exact(&mut bytes)?;
        } else {
            input.take(N as u64).read_exact(&mut bytes)?;
        }
        Ok(bytes)
    }

    pub(crate) fn bounded_bytes(&mut self, entry: &Entry, limit: u64) -> io::Result<Vec<u8>> {
        if entry.directory || entry.size > limit || entry.compressed > limit {
            return Err(invalid("inner APK exceeds decompression limit"));
        }
        let mut bytes = Vec::new();
        let cap = usize::try_from(entry.size + 1).map_err(io::Error::other)?;
        bytes.try_reserve_exact(cap).map_err(io::Error::other)?;
        self.reader.seek(SeekFrom::Start(entry.offset))?;
        let mut input = (&mut self.reader).take(entry.compressed);
        if entry.deflated {
            read_deflated(&mut input, entry.compressed, entry.size, &mut bytes)?;
        } else {
            input.read_to_end(&mut bytes)?;
        }
        if bytes.len() as u64 != entry.size || crc32fast::hash(&bytes) != entry.crc {
            return Err(invalid("inner APK decompressed size or CRC disagrees with ZIP directory"));
        }
        Ok(bytes)
    }
}


// Check a full deflate stream for a genuine end marker, exact input byte
// consumption and bounded output without passing declared lengths to a decoder allocation.
fn read_deflated(
    reader: &mut impl Read,
    compressed: u64,
    size: u64,
    bytes: &mut Vec<u8>,
) -> io::Result<()> {
    let mut decoder = Decompress::new(false);
    let mut input = [0; 8192];
    let mut output = [0; 8192];
    let (mut start, mut end) = (0, 0);
    loop {
        if start == end && decoder.total_in() < compressed {
            end = reader.read(&mut input)?;
            start = 0;
            if end == 0 {
                return Err(invalid("truncated inner APK deflate input"));
            }
        }
        let cap = (size + 1 - bytes.len() as u64).min(output.len() as u64) as usize;
        let (old_input, old_output) = (decoder.total_in(), decoder.total_out());
        let status = decoder.decompress(&input[start..end], &mut output[..cap], FlushDecompress::None)
            .map_err(io::Error::other)?;
        let consumed = (decoder.total_in() - old_input) as usize;
        let written = (decoder.total_out() - old_output) as usize;
        start += consumed;
        bytes.extend_from_slice(&output[..written]);
        if bytes.len() as u64 > size {
            return Err(invalid("inner APK exceeds declared expanded size"));
        }
        if status == Status::StreamEnd {
            return if decoder.total_in() == compressed {
                Ok(())
            } else {
                Err(invalid("inner APK has trailing compressed data"))
            };
        }
        if consumed == 0 && written == 0 {
            return Err(invalid("inner APK deflate stream did not finish"));
        }
    }
}
