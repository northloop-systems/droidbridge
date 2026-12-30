//! The player and its thread, which hands the samples to the program that plays them
//! (src/launcher/audio.rs). That takes them at the speed at which it plays.
use super::{abi::*, address, code, QUEUE};
use core::ffi::c_void;
use ddb_system::{sleep, spawn, thread, Block, File, Mutex, Once, Thread};

pub const MAX_BUFFERS: usize = 255;
pub const MAX_BYTES: usize = 1 << 22;

#[derive(Clone, Copy)]
pub struct Callback { pub function: BufferCallback, pub context: *mut c_void }
// SAFETY: OpenSL ES calls this from a thread of its own, which the app expects.
unsafe impl Send for Callback {}

pub struct Player {
    pub realized: bool, pub state: u32, pub callback: Option<Callback>,
    /// How loud, in hundredths of a decibel.
    pub level: i16, pub mute: bool,
    rate: u32, channels: u32, capacity: usize,
    /// The buffer that plays is not in here, but counts until it is done.
    buffers: [Option<Block<u8>>; MAX_BUFFERS], first: usize, count: usize,
    /// How many buffers are done, and frames.
    done: u32, frames: u64,
    /// Change when the buffer that plays has to stop, and when it is also gone.
    stops: u32, clears: u32,
}
impl Player {
    pub fn new(rate: u32, channels: u32, capacity: usize) -> Self {
        Self { realized: false, state: STOPPED, callback: None, level: 0, mute: false, rate, channels, capacity, buffers: [const { None }; MAX_BUFFERS], first: 0, count: 0, done: 0, frames: 0, stops: 0, clears: 0 }
    }
    fn frame(&self) -> usize { 2 * self.channels as usize }
    pub fn set(&mut self, state: u32) {
        self.state = state;
        // What plays starts again after a stop.
        if state == STOPPED { self.stops = self.stops.wrapping_add(1); self.frames = 0; }
    }
    pub fn add(&mut self, data: &[u8]) -> Result<(), ResultCode> {
        if data.len() % self.frame() != 0 { return Err(INVALID); }
        if self.count == self.capacity { return Err(BUFFER_INSUFFICIENT); }
        let mut buffer = Block::new(data.len()).ok_or(IO_ERROR)?;
        buffer.copy_from_slice(data);
        self.buffers[(self.first + self.count) % MAX_BUFFERS] = Some(buffer);
        self.count += 1;
        Ok(())
    }
    pub fn clear(&mut self) {
        self.buffers.fill_with(|| None);
        (self.count, self.done) = (0, 0);
        self.stops = self.stops.wrapping_add(1);
        self.clears = self.clears.wrapping_add(1);
    }
    /// What to multiply samples with.
    fn gain(&self) -> f32 {
        if self.mute || self.level <= -9600 { return 0.; }
        // A decibel, or a hundredth of one, less each time.
        (0..self.level.unsigned_abs() / 100).fold(1., |gain: f32, _| gain * 0.891_250_9) * (0..self.level.unsigned_abs() % 100).fold(1., |gain: f32, _| gain * 0.998_849_4)
    }
    pub fn queue(&self) -> QueueState { QueueState { count: self.count as u32, index: self.done } }
    pub fn milliseconds(&self) -> u32 { u32::try_from(self.frames * 1000 / u64::from(self.rate)).unwrap_or(u32::MAX) }
}

struct State {
    player: Option<Player>, thread: Option<Thread>,
    /// Which player this is. A thread serves one player, and takes it by its number.
    number: u32, taken: u32,
    /// The thread of the player, by its number in the system.
    id: i32,
}
static STATE: Mutex<State> = Mutex::new(State { player: None, thread: None, number: 0, taken: 0, id: 0 });
static PIPE: Once<File> = Once::new();

pub fn with(act: impl FnOnce(&mut Player) -> Result<(), ResultCode>) -> ResultCode {
    code(STATE.lock().player.as_mut().ok_or(PRECONDITIONS).and_then(act))
}
/// The same for a player that the app has realized.
pub fn ready(act: impl FnOnce(&mut Player) -> Result<(), ResultCode>) -> ResultCode {
    with(|player| if player.realized { act(player) } else { Err(PRECONDITIONS) })
}

pub fn start(player: Player) -> Result<(), ResultCode> {
    PIPE.get_or(|| File::pipe(c"/ddb-live/audio")).ok_or(IO_ERROR)?;
    let mut state = STATE.lock();
    if state.player.is_some() { return Err(PRECONDITIONS); }
    state.number = state.number.wrapping_add(1);
    state.player = Some(player);
    state.thread = spawn(run);
    if state.thread.is_none() { state.player = None; return Err(IO_ERROR); }
    Ok(())
}
/// After this the app hears nothing more from the player.
pub fn destroy() {
    let mut state = STATE.lock();
    state.player = None;
    // An app may do this in its callback, on the thread that would have to end first.
    let itself = state.taken == state.number && state.id == thread();
    let ended = state.thread.take();
    drop(state);
    if let Some(ended) = ended.filter(|_| !itself) { ended.join(); }
}

/// A block for the pipe is written as a whole or not at all, up to this size.
const WHOLE: usize = 4096;
const HEADER: usize = 12;

/// The player with this number, if it is still there.
fn mine(state: &mut State, number: u32) -> Option<&mut Player> { state.player.as_mut().filter(|_| state.number == number) }

/// Plays a buffer to its end, or until it has to stop.
fn play(number: u32, buffer: &[u8], stops: u32, rate: u32, channels: u32) {
    let Some(pipe) = PIPE.get() else { return; };
    let mut block = [0; WHOLE];
    for part in buffer.chunks((WHOLE - HEADER) / 4 * 4) {
        for (to, word) in block.chunks_exact_mut(4).zip([rate, channels, part.len() as u32]) { to.copy_from_slice(&word.to_le_bytes()); }
        let mut waited = 0;
        loop {
            let (paused, gain) = match mine(&mut STATE.lock(), number) { Some(player) if player.stops == stops => (player.state == PAUSED, player.gain()), _ => return };
            if paused { sleep(10_000_000); continue; }
            block[HEADER..HEADER + part.len()].copy_from_slice(part);
            if gain != 1. {
                for sample in block[HEADER..HEADER + part.len()].chunks_exact_mut(2) {
                    let quieter = (f32::from(i16::from_le_bytes([sample[0], sample[1]])) * gain) as i16;
                    sample.copy_from_slice(&quieter.to_le_bytes());
                }
            }
            if pipe.write(&block[..HEADER + part.len()]).is_some() { break; }
            // Nobody plays it, so this part is lost.
            if waited == 250 { break; }
            waited += 1;
            sleep(2_000_000);
        }
    }
}

fn run() {
    let number = {
        let mut state = STATE.lock();
        // Another thread may have it already, if the app was quick to make a new one.
        if state.player.is_none() || state.taken == state.number { return; }
        (state.taken, state.id) = (state.number, thread());
        state.number
    };
    loop {
        let playing;
        let next = {
            let mut state = STATE.lock();
            let Some(player) = mine(&mut state, number) else { return; };
            playing = player.state == PLAYING;
            if playing { let first = player.first; player.buffers[first].take().map(|buffer| (buffer, player.stops, player.clears, player.rate, player.channels)) } else { None }
        };
        let Some((buffer, stops, clears, rate, channels)) = next else { sleep(if playing { 2_000_000 } else { 10_000_000 }); continue; };
        play(number, &buffer, stops, rate, channels);
        let callback = {
            let mut state = STATE.lock();
            let Some(player) = mine(&mut state, number) else { return; };
            if player.clears != clears { continue; }
            let first = player.first;
            if player.stops != stops { player.buffers[first] = Some(buffer); continue; }
            player.first = (first + 1) % MAX_BUFFERS;
            player.count -= 1;
            player.done = player.done.wrapping_add(1);
            player.frames += (buffer.len() / player.frame()) as u64;
            player.callback
        };
        if let Some(Callback { function, context }) = callback {
            // SAFETY: The app gave this function and its context for this.
            unsafe { function(address(&QUEUE), context); }
        }
    }
}
