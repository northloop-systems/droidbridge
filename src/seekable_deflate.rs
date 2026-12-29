//! Bounded seekable Deflate view for a large nested APK. No expanded file.
use crate::invalid;
use miniz_oxide::{inflate::stream::{inflate, InflateState}, DataFormat, MZFlush, MZStatus};
use std::io::{self, Read, Seek, SeekFrom};

const IO_BUFFER: usize = 64 * 1024;
const SPAN: u64 = 4 * 1024 * 1024;
const MAX_POINTS: usize = 513;
const CACHE_SLOTS: usize = 2;
const MAX_PAGE: u64 = 2 * SPAN;

/// Raw Deflate, not gzip or zlib wrappers. A copy continues from the same place.
#[derive(Clone)]
struct Inflater(Box<InflateState>);

impl Inflater {
    fn new() -> Self { Self(InflateState::new_boxed(DataFormat::Raw)) }

    fn step(&mut self, input: &[u8], output: &mut [u8]) -> io::Result<Step> {
        let step = inflate(&mut self.0, input, output, MZFlush::None);
        let finished = match step.status {
            Ok(MZStatus::StreamEnd) => true,
            // A step without progress would repeat forever.
            Ok(_) if step.bytes_consumed + step.bytes_written > 0 => false,
            _ => return Err(invalid("truncated or invalid raw Deflate stream")),
        };
        Ok(Step { consumed: step.bytes_consumed, written: step.bytes_written, finished })
    }
}

struct Step {
    consumed: usize,
    written: usize,
    finished: bool,
}

/// Where reading can start again, and the decoder as it was there.
struct Restart {
    expanded: u64,
    compressed: u64,
    state: Inflater,
}

struct Input {
    bytes: Box<[u8]>,
    cursor: usize,
    used: usize,
    loaded: u64,
    end: u64,
}

impl Input {
    fn from(loaded: u64, end: u64) -> Self {
        Self { bytes: vec![0; IO_BUFFER].into_boxed_slice(), cursor: 0, used: 0, loaded, end }
    }

    fn fill<R: Read>(&mut self, reader: &mut R) -> io::Result<&[u8]> {
        if self.cursor == self.used && self.loaded < self.end {
            let wanted = (self.end - self.loaded).min(IO_BUFFER as u64) as usize;
            self.used = reader.read(&mut self.bytes[..wanted])?;
            self.cursor = 0;
            if self.used == 0 {
                return Err(invalid("nested APK compressed extent is truncated"));
            }
            self.loaded += self.used as u64;
        }
        Ok(&self.bytes[self.cursor..self.used])
    }
}

struct Page {
    start: u64,
    data: Vec<u8>,
}

pub(crate) struct DeflateView<R> {
    reader: R,
    offset: u64,
    len: u64,
    compressed: u64,
    points: Vec<Restart>,
    position: u64,
    replay_remaining: u64,
    replayed: u64,
    pages: Vec<Page>,
}

impl<R: Read + Seek> DeflateView<R> {
    pub(crate) fn verified(mut reader: R, offset: u64, compressed: u64, len: u64, crc: u32) -> io::Result<Self> {
        let end = offset.checked_add(compressed).ok_or_else(|| invalid("nested APK range overflow"))?;
        reader.seek(SeekFrom::Start(offset))?;
        let mut input = Input::from(offset, end);
        let mut state = Inflater::new();
        let mut out = vec![0; IO_BUFFER];
        let mut checksum = crc32fast::Hasher::new();
        let mut points = vec![Restart { expanded: 0, compressed: 0, state: state.clone() }];
        let (mut read, mut written) = (0u64, 0u64);
        loop {
            let cap = (len - written + 1).min(IO_BUFFER as u64) as usize;
            let step = state.step(input.fill(&mut reader)?, &mut out[..cap])?;
            input.cursor += step.consumed;
            read += step.consumed as u64;
            written += step.written as u64;
            if written > len {
                return Err(invalid("nested APK exceeds its declared expanded extent"));
            }
            let previous = points.last().map_or(0, |point| point.expanded);
            checksum.update(&out[..step.written]);
            if step.finished {
                if written != len || read != compressed || checksum.finalize() != crc {
                    return Err(invalid("nested APK expanded size, Deflate end, or CRC does not match"));
                }
                break;
            }
            if written - previous >= SPAN {
                if points.len() == MAX_POINTS {
                    return Err(invalid("nested APK checkpoint count limit"));
                }
                points.push(Restart { expanded: written, compressed: read, state: state.clone() });
            }
        }
        Ok(Self {
            reader, offset, len, compressed, points, position: 0,
            replay_remaining: len.saturating_mul(5).saturating_add(128 * 1024 * 1024), replayed: 0,
            pages: Vec::with_capacity(CACHE_SLOTS),
        })
    }

    pub(crate) fn retained_bytes(&self) -> usize {
        self.points.len() * size_of::<InflateState>()
            + self.pages.iter().map(|page| page.data.capacity()).sum::<usize>()
    }

    pub(crate) fn checkpoints(&self) -> usize { self.points.len() }
    pub(crate) fn replayed_bytes(&self) -> u64 { self.replayed }

    fn page(&mut self, at: u64) -> io::Result<usize> {
        // Align each page to an actual restart point. Those are not exactly a
        // span apart, so other pages would inflate much of the data twice.
        let i = self.points.partition_point(|point| point.expanded <= at).saturating_sub(1);
        let point = &self.points[i];
        let region_end = self.points.get(i + 1).map_or(self.len, |next| next.expanded);
        let start = point.expanded + (at - point.expanded) / MAX_PAGE * MAX_PAGE;
        if let Some(index) = self.pages.iter().position(|p| p.start == start) {
            let page = self.pages.remove(index);
            self.pages.push(page);
            return Ok(self.pages.len() - 1);
        }
        let wanted = (region_end - start).min(MAX_PAGE);
        let replay = start - point.expanded + wanted;
        if replay > self.replay_remaining {
            return Err(invalid("nested APK index replay budget exceeded"));
        }
        self.replay_remaining -= replay;
        self.replayed += replay;
        // Evict before allocating the replacement page to also bound peak
        // resident page storage, not just the after-read steady state.
        if self.pages.len() == CACHE_SLOTS {
            self.pages.remove(0);
        }
        let compressed_start = self.offset + point.compressed;
        let mut state = point.state.clone();
        self.reader.seek(SeekFrom::Start(compressed_start))?;
        let mut input = Input::from(compressed_start, self.offset + self.compressed);
        let mut buffer = vec![0; IO_BUFFER];
        let mut expanded = point.expanded;
        let end = start + wanted;
        let mut data = Vec::new();
        data.try_reserve_exact(wanted as usize).map_err(io::Error::other)?;
        while expanded < end {
            let cap = (end - expanded).min(IO_BUFFER as u64) as usize;
            let step = state.step(input.fill(&mut self.reader)?, &mut buffer[..cap])?;
            input.cursor += step.consumed;
            let next = expanded + step.written as u64;
            if next > start {
                let keep = start.saturating_sub(expanded) as usize;
                data.extend_from_slice(&buffer[keep..step.written]);
            }
            expanded = next;
            if step.finished && expanded != end {
                return Err(invalid("indexed nested APK finished early"));
            }
        }
        if data.len() != wanted as usize {
            return Err(invalid("indexed nested APK read produced wrong extent"));
        }
        self.pages.push(Page { start, data });
        Ok(self.pages.len() - 1)
    }
}

impl<R: Read + Seek> Read for DeflateView<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.position >= self.len {
            return Ok(0);
        }
        let i = self.page(self.position)?;
        let page = &self.pages[i];
        let at = (self.position - page.start) as usize;
        let count = out.len().min(page.data.len() - at);
        out[..count].copy_from_slice(&page.data[at..at + count]);
        self.position += count as u64;
        Ok(count)
    }
}

pub(crate) fn seek_pos(position: u64, len: u64, seek: SeekFrom) -> io::Result<u64> {
    match seek {
        SeekFrom::Start(pos) => Some(pos),
        SeekFrom::Current(delta) => position.checked_add_signed(delta),
        SeekFrom::End(delta) => len.checked_add_signed(delta),
    }.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "negative or overflowing APK offset"))
}

impl<R: Read + Seek> Seek for DeflateView<R> {
    fn seek(&mut self, seek: SeekFrom) -> io::Result<u64> {
        self.position = seek_pos(self.position, self.len, seek)?;
        Ok(self.position)
    }
}

#[cfg(test)]
mod tests;
