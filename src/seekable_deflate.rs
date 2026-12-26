//! Bounded seekable Deflate view for a large nested APK. No expanded file.
use std::{
    ffi::{c_char, c_int, c_uint, c_ulong, c_void},
    io::{self, Read, Seek, SeekFrom},
};

const WINDOW: usize = 32 * 1024;
const IO_BUFFER: usize = 64 * 1024;
const SPAN: u64 = 4 * 1024 * 1024;
const MAX_GAP: u64 = 64 * 1024 * 1024;
const MAX_POINTS: usize = 513;
const CACHE_SLOTS: usize = 2;
const MAX_PAGE: u64 = 2 * SPAN;
const Z_OK: c_int = 0;
const Z_STREAM_END: c_int = 1;
const Z_NO_FLUSH: c_int = 0;
const Z_BLOCK: c_int = 5;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// zlib.h's z_stream. The initialized stream stays pinned in its Box for the
// entire lifetime of its zlib state. Only raw Deflate, not gzip/zlib wrappers.
type Alloc = unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void, *mut c_void);

#[repr(C)]
struct ZStream {
    next_in: *const u8,
    avail_in: c_uint,
    total_in: c_ulong,
    next_out: *mut u8,
    avail_out: c_uint,
    total_out: c_ulong,
    msg: *mut c_char,
    state: *mut c_void,
    zalloc: Option<Alloc>,
    zfree: Option<Free>,
    opaque: *mut c_void,
    data_type: c_int,
    adler: c_ulong,
    reserved: c_ulong,
}

#[link(name = "z")]
extern "C" {
    fn zlibVersion() -> *const c_char;
    fn inflateInit2_(state: *mut ZStream, bits: c_int, version: *const c_char, size: c_int) -> c_int;
    fn inflateEnd(state: *mut ZStream) -> c_int;
    fn inflate(state: *mut ZStream, mode: c_int) -> c_int;
    fn inflateGetDictionary(state: *mut ZStream, dict: *mut u8, length: *mut c_uint) -> c_int;
    fn inflateSetDictionary(state: *mut ZStream, dict: *const u8, length: c_uint) -> c_int;
    fn inflatePrime(state: *mut ZStream, bits: c_int, value: c_int) -> c_int;
}

struct Inflater(Box<ZStream>);

impl Inflater {
    fn new() -> io::Result<Self> {
        // All fields of z_stream admit zero; null callbacks select zlib's
        // allocator. Init2 verifies both the library ABI version and C size.
        let mut state = Box::new(unsafe { std::mem::zeroed::<ZStream>() });
        let result = unsafe {
            inflateInit2_(
                state.as_mut(),
                -15,
                zlibVersion(),
                std::mem::size_of::<ZStream>() as c_int,
            )
        };
        if result != Z_OK {
            return Err(invalid("raw Deflate decoder initialization failed"));
        }
        Ok(Self(state))
    }

    fn step(&mut self, input: &[u8], output: &mut [u8], mode: c_int) -> io::Result<Step> {
        if input.len() > IO_BUFFER || output.is_empty() || output.len() > IO_BUFFER {
            return Err(invalid("raw Deflate working-buffer budget"));
        }
        self.0.next_in = input.as_ptr();
        self.0.avail_in = input.len() as c_uint;
        self.0.next_out = output.as_mut_ptr();
        self.0.avail_out = output.len() as c_uint;
        let status = unsafe { inflate(self.0.as_mut(), mode) };
        let consumed = input.len().checked_sub(self.0.avail_in as usize)
            .ok_or_else(|| invalid("invalid raw Deflate input consumption"))?;
        let written = output.len().checked_sub(self.0.avail_out as usize)
            .ok_or_else(|| invalid("invalid raw Deflate output consumption"))?;
        // zlib never owns the borrowed buffers; clear pointers between steps.
        self.0.next_in = std::ptr::null();
        self.0.next_out = std::ptr::null_mut();
        self.0.avail_in = 0;
        self.0.avail_out = 0;
        if status != Z_OK && status != Z_STREAM_END {
            return Err(invalid("truncated or invalid raw Deflate stream"));
        }
        if status != Z_STREAM_END && consumed == 0 && written == 0 {
            return Err(invalid("raw Deflate decoder made no progress"));
        }
        Ok(Step { consumed, written, finished: status == Z_STREAM_END })
    }

    fn bits_at_boundary(&self) -> Option<u8> {
        // At a non-final Z_BLOCK boundary the low bits report the unread
        // tail of the previous input byte.
        let data = self.0.data_type;
        (data & 192 == 128 && data & 63 < 8).then_some((data & 7) as u8)
    }

    fn dictionary(&mut self) -> io::Result<Box<[u8]>> {
        let mut bytes = vec![0; WINDOW];
        let mut length = 0;
        let result = unsafe { inflateGetDictionary(self.0.as_mut(), bytes.as_mut_ptr(), &mut length) };
        if result != Z_OK || length as usize > WINDOW {
            return Err(invalid("could not capture raw Deflate restart window"));
        }
        bytes.truncate(length as usize);
        Ok(bytes.into_boxed_slice())
    }

    fn resume(&mut self, point: &Restart, partial: u8) -> io::Result<()> {
        if point.bits > 0
            && unsafe { inflatePrime(self.0.as_mut(), point.bits.into(), (partial >> (8 - point.bits)).into()) } != Z_OK
        {
            return Err(invalid("could not apply raw Deflate restart bits"));
        }
        if !point.window.is_empty()
            && unsafe {
                inflateSetDictionary(self.0.as_mut(), point.window.as_ptr(), point.window.len() as c_uint)
            } != Z_OK
        {
            return Err(invalid("could not apply raw Deflate restart window"));
        }
        Ok(())
    }
}

impl Drop for Inflater {
    fn drop(&mut self) {
        unsafe { inflateEnd(self.0.as_mut()) };
    }
}

struct Step {
    consumed: usize,
    written: usize,
    finished: bool,
}

#[derive(Debug)]
struct Restart {
    expanded: u64,
    compressed: u64,
    bits: u8,
    window: Box<[u8]>,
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
        let mut state = Inflater::new()?;
        let mut out = vec![0; IO_BUFFER];
        let mut checksum = crc32fast::Hasher::new();
        let mut points = vec![Restart { expanded: 0, compressed: 0, bits: 0, window: Box::new([]) }];
        let (mut read, mut written) = (0u64, 0u64);
        loop {
            let cap = (len - written + 1).min(IO_BUFFER as u64) as usize;
            let step = state.step(input.fill(&mut reader)?, &mut out[..cap], Z_BLOCK)?;
            input.cursor += step.consumed;
            read += step.consumed as u64;
            written += step.written as u64;
            if written > len {
                return Err(invalid("nested APK exceeds its declared expanded extent"));
            }
            let previous = points.last().map_or(0, |point| point.expanded);
            if written - previous > MAX_GAP {
                return Err(invalid("nested APK Deflate checkpoints exceed replay span limit"));
            }
            checksum.update(&out[..step.written]);
            if step.finished {
                if written != len || read != compressed || checksum.finalize() != crc {
                    return Err(invalid("nested APK expanded size, Deflate end, or CRC does not match"));
                }
                break;
            }
            if written - previous >= SPAN {
                if let Some(bits) = state.bits_at_boundary() {
                    if points.len() == MAX_POINTS {
                        return Err(invalid("nested APK checkpoint count limit"));
                    }
                    points.push(Restart { expanded: written, compressed: read, bits, window: state.dictionary()? });
                }
            }
        }
        Ok(Self {
            reader, offset, len, compressed, points, position: 0,
            replay_remaining: len.saturating_mul(5).saturating_add(128 * 1024 * 1024), replayed: 0,
            pages: Vec::with_capacity(CACHE_SLOTS),
        })
    }

    pub(crate) fn retained_bytes(&self) -> usize {
        self.points.iter().map(|point| point.window.len()).sum::<usize>()
            + self.pages.iter().map(|page| page.data.capacity()).sum::<usize>()
    }

    pub(crate) fn checkpoints(&self) -> usize { self.points.len() }
    pub(crate) fn replayed_bytes(&self) -> u64 { self.replayed }

    fn page(&mut self, at: u64) -> io::Result<usize> {
        // Align each page to an actual restart point. File-zero alignment
        // drifts behind real Deflate block boundaries and can reinflate the
        // entire predecessor span for every page during a sequential pass.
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
        let mut state = Inflater::new()?;
        let mut partial = [0u8];
        if point.bits != 0 {
            self.reader.seek(SeekFrom::Start(compressed_start - 1))?;
            self.reader.read_exact(&mut partial)?;
        } else {
            self.reader.seek(SeekFrom::Start(compressed_start))?;
        }
        state.resume(point, partial[0])?;
        let mut input = Input::from(compressed_start, self.offset + self.compressed);
        let mut buffer = vec![0; IO_BUFFER];
        let mut expanded = point.expanded;
        let end = start + wanted;
        let mut data = Vec::new();
        data.try_reserve_exact(wanted as usize).map_err(io::Error::other)?;
        while expanded < end {
            let cap = (end - expanded).min(IO_BUFFER as u64) as usize;
            let step = state.step(input.fill(&mut self.reader)?, &mut buffer[..cap], Z_NO_FLUSH)?;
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
