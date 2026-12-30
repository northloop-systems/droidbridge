//! The streams, and the thread of each that asks the app for samples. They go to the
//! program that plays them (src/launcher/audio.rs), which takes them as fast as it plays.
use super::{abi::*, Builder};
use core::{ffi::c_void, ptr, slice};
use ddb_system::{sleep, spawn, thread, uptime, Block, File, Mutex, Once, Thread};

pub struct Stream {
    pub settings: Builder, pub state: i32, pub burst: i32, pub size: i32,
    /// How many were handed over.
    pub frames: i64,
    /// Which stream has this place, counted from one. The thread knows its own by it.
    pub number: u32,
    open: bool, thread: Option<Thread>,
    /// A thread is wanted, and then which it is, by its number in the system.
    wanted: bool, id: i32,
    /// The thread is in the app's function.
    calling: bool,
}
// SAFETY: The pointers are the app's. It gives them back on a thread that AAudio makes, and expects that.
unsafe impl Send for Stream {}
pub type Place = Mutex<Stream>;
/// The app knows a stream by the address of its place.
pub type Handle = *const Place;

const NOTHING: Builder = Builder {
    rate: 0, channels: 0, mask: 0, format: 0, direction: 0, sharing: 0, performance: 0, capacity: 0, usage: 0, content: 0, callback_frames: 0, data: None, context: ptr::null_mut(),
};
static PLACES: [Place; 8] = [const { Mutex::new(Stream {
    settings: NOTHING, state: UNINITIALIZED, burst: 0, size: 0, frames: 0, number: 0, open: false, thread: None, wanted: false, id: 0, calling: false,
}) }; 8];
static PIPE: Once<File> = Once::new();
/// One stream is opened at a time, so that each gets its own thread.
static OPENING: Mutex<()> = Mutex::new(());

pub fn place(handle: Handle) -> Option<&'static Place> { PLACES.iter().find(|&place| ptr::eq(place, handle) && place.lock().open) }

/// A block for the pipe is written as a whole or not at all, up to this size.
const WHOLE: usize = 4096;
const HEADER: usize = 12;
const LONGEST: i32 = 1 << 16;

/// What the app said, with the rest filled in, if there can be such a stream.
fn complete(mut wanted: Builder) -> Result<(Builder, i32), i32> {
    let default = |value: &mut i32, usual| if *value == 0 { *value = usual; };
    default(&mut wanted.rate, 48000);
    default(&mut wanted.channels, 2);
    default(&mut wanted.format, FORMAT_I16);
    default(&mut wanted.performance, PERFORMANCE_NONE);
    default(&mut wanted.usage, 1);
    default(&mut wanted.content, 2);
    if wanted.direction != OUTPUT { return Err(ERROR_UNAVAILABLE); }
    if !(8000..=192_000).contains(&wanted.rate) { return Err(ERROR_INVALID_RATE); }
    if !(1..=8).contains(&wanted.channels) || !(0..=LONGEST).contains(&wanted.callback_frames) || wanted.capacity < 0 { return Err(ERROR_OUT_OF_RANGE); }
    if ![FORMAT_I16, FORMAT_FLOAT].contains(&wanted.format) { return Err(ERROR_INVALID_FORMAT); }
    if wanted.mask == 0 { wanted.mask = (1 << wanted.channels) - 1; }
    // A hundredth of a second, if that fits into a block.
    let burst = (wanted.rate / 100).min((WHOLE - HEADER) as i32 / (2 * wanted.channels));
    wanted.capacity = wanted.capacity.clamp(8 * burst, LONGEST).max(2 * wanted.callback_frames);
    Ok((wanted, burst))
}

pub fn open(wanted: Builder) -> Result<Handle, i32> {
    let (settings, burst) = complete(wanted)?;
    PIPE.get_or(|| File::pipe(c"/ddb-live/audio")).ok_or(ERROR_NO_SERVICE)?;
    let _opening = OPENING.lock();
    for place in &PLACES {
        let mut stream = place.lock();
        if stream.open { continue; }
        *stream = Stream {
            settings, state: OPEN, burst, size: 2 * burst, frames: 0, number: stream.number.wrapping_add(1),
            open: true, thread: None, wanted: settings.data.is_some(), id: 0, calling: false,
        };
        if stream.wanted {
            stream.thread = spawn(run);
            if stream.thread.is_none() { (stream.open, stream.wanted) = (false, false); return Err(ERROR_NO_MEMORY); }
        }
        drop(stream);
        while place.lock().wanted { sleep(100_000); }
        return Ok(place);
    }
    Err(ERROR_NO_FREE_HANDLES)
}
/// After this the app is not asked any more, unless it does this while it is.
pub fn close(place: &Place) -> Result<(), i32> {
    let mut stream = place.lock();
    (stream.open, stream.state) = (false, UNINITIALIZED);
    let itself = stream.id == thread();
    let ended = stream.thread.take();
    drop(stream);
    if let Some(ended) = ended.filter(|_| !itself) { ended.join(); }
    Ok(())
}
pub fn set(place: &Place, state: i32) -> Result<(), i32> {
    let number = {
        let mut stream = place.lock();
        // One that never started has nothing to pause.
        if stream.state != OPEN || state != PAUSED { stream.state = state; }
        stream.number
    };
    // An app may let go of what its function uses once the stream has stopped.
    if state == STARTED { return Ok(()); }
    loop {
        let stream = place.lock();
        if !stream.calling || stream.id == thread() || stream.number != number { break; }
        drop(stream);
        sleep(1_000_000);
    }
    Ok(())
}

/// Samples of one of the two kinds.
pub enum Samples<'a> { I16(&'a [i16]), Float(&'a [f32]) }
impl Samples<'_> {
    /// # Safety
    /// There are that many samples of this format, for as long as this is used.
    pub unsafe fn new(from: *const c_void, count: usize, format: i32) -> Self {
        if format == FORMAT_FLOAT { Self::Float(slice::from_raw_parts(from.cast(), count)) } else { Self::I16(slice::from_raw_parts(from.cast(), count)) }
    }
    fn len(&self) -> usize { match self { Self::I16(all) => all.len(), Self::Float(all) => all.len() } }
    /// Those from `at` on, as the pipe takes them.
    fn copy(&self, at: usize, to: &mut [u8]) {
        for (i, to) in to.chunks_exact_mut(2).enumerate() {
            let value = match self { Self::I16(all) => all[at + i], Self::Float(all) => (all[at + i] * 32768.) as i16 };
            to.copy_from_slice(&value.to_le_bytes());
        }
    }
}

/// Hands them over, until this time or as long as the stream plays, and says how many frames that were.
pub fn send(place: &Place, number: u32, samples: &Samples, end: Option<i64>) -> usize {
    let Some(pipe) = PIPE.get() else { return 0; };
    let (rate, channels) = { let settings = &place.lock().settings; (settings.rate, settings.channels) };
    let most = (WHOLE - HEADER) / 2 / channels as usize * channels as usize;
    let (mut block, mut at) = ([0; WHOLE], 0);
    while at < samples.len() {
        let count = most.min(samples.len() - at);
        let size = 2 * count;
        for (to, word) in block.chunks_exact_mut(4).zip([rate, channels, size as i32]) { to.copy_from_slice(&word.to_le_bytes()); }
        samples.copy(at, &mut block[HEADER..HEADER + size]);
        loop {
            {
                let mut stream = place.lock();
                if !stream.open || stream.number != number || end.is_none() && stream.state != STARTED { return at / channels as usize; }
                if ![PAUSED, STOPPED, FLUSHED].contains(&stream.state) && pipe.write(&block[..HEADER + size]).is_some() {
                    stream.frames += (count / channels as usize) as i64;
                    break;
                }
            }
            if end.is_some_and(|end| uptime() >= end) { return at / channels as usize; }
            sleep(2_000_000);
        }
        at += count;
    }
    at / channels as usize
}

/// The thread of a stream whose app wants to be asked.
fn run() {
    let mut found = None;
    for place in &PLACES {
        let mut stream = place.lock();
        if stream.wanted {
            (stream.wanted, stream.id) = (false, thread());
            found = Some((place, stream.number, stream.settings));
            break;
        }
    }
    let Some((place, number, settings)) = found else { return; };
    let Some(function) = settings.data else { return; };
    let frames = if settings.callback_frames == 0 { place.lock().burst } else { settings.callback_frames };
    let count = frames as usize * settings.channels as usize;
    // Large enough for either kind of samples.
    let Some(mut buffer) = Block::<f32>::new(count) else { return; };
    loop {
        {
            let mut stream = place.lock();
            if !stream.open || stream.number != number { return; }
            stream.calling = stream.state == STARTED;
            if !stream.calling { drop(stream); sleep(4_000_000); continue; }
        }
        buffer.fill(0.);
        // SAFETY: The app gave this function and its context for this, and the buffer has that many frames.
        let result = unsafe { function(place, settings.context, buffer.as_mut_ptr().cast(), frames) };
        {
            let mut stream = place.lock();
            if stream.number != number { return; }
            stream.calling = false;
        }
        // SAFETY: It is as long as this for floats, and twice as long for the others.
        let samples = unsafe { Samples::new(buffer.as_ptr().cast(), count, settings.format) };
        send(place, number, &samples, None);
        if result != 0 {
            let mut stream = place.lock();
            if stream.number == number && stream.state == STARTED { stream.state = STOPPED; }
        }
    }
}
