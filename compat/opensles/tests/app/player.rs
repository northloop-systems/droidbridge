//! An app that plays sound as Android's examples do. What it sees goes to its output.
#![allow(clippy::undocumented_unsafe_blocks)] // Each only calls what the library gave, as a C program does.
use ddb_opensles::{abi::*, slCreateEngine, SL_IID_ANDROIDSIMPLEBUFFERQUEUE, SL_IID_ANDROIDCONFIGURATION, SL_IID_BUFFERQUEUE, SL_IID_ENGINE, SL_IID_PLAY, SL_IID_RECORD, SL_IID_VOLUME};
use std::{env, ffi::c_void, mem::transmute_copy, ptr::{self, from_mut, null, null_mut}, sync::{atomic::{AtomicU32, AtomicU8, Ordering}, Mutex}, thread::sleep, time::Duration};

type Out<T> = *const *const T;
const REVERB: InterfaceId = InterfaceId { time_low: 1, ..ENGINE_ID };

/// An object of the engine.
struct Thing(Object);
impl Thing {
    fn make(create: impl FnOnce(*mut Object) -> u32) -> Result<Self, u32> {
        let mut object = 1 as Object;
        match create(&mut object) { 0 => Ok(Self(object)), code => { assert!(object.is_null() || object as usize == 1); Err(code) } }
    }
    fn realize(&self) -> u32 { unsafe { ((**self.0).realize)(self.0, 0) } }
    fn state(&self) -> (u32, u32) { let mut state = 0; (unsafe { ((**self.0).get_state)(self.0, &mut state) }, state) }
    fn get<T>(&self, id: &InterfaceId) -> Result<Out<T>, u32> {
        let mut out: Out<T> = null();
        match unsafe { ((**self.0).get_interface)(self.0, id, from_mut(&mut out).cast()) } { 0 => Ok(out), code => { assert!(out.is_null()); Err(code) } }
    }
    fn destroy(&self) { unsafe { ((**self.0).destroy)(self.0) } }
}
/// The name as a C program sees it.
fn id<T>(name: &T) -> &'static InterfaceId { unsafe { &*transmute_copy::<T, Iid>(name) } }

fn engine(interfaces: &[(&InterfaceId, u32)]) -> Result<Thing, u32> {
    let (ids, needed): (Vec<Iid>, Vec<u32>) = interfaces.iter().map(|(id, needed)| (ptr::from_ref(*id), *needed)).unzip();
    let option = EngineOption { feature: 1, data: 1 };
    Thing::make(|out| unsafe { slCreateEngine(out, 1, &option, ids.len() as u32, ids.as_ptr(), needed.as_ptr()) })
}
fn output(make: Engine, engine: Engine, interfaces: &[(&InterfaceId, u32)]) -> Result<Thing, u32> {
    let (ids, needed): (Vec<Iid>, Vec<u32>) = interfaces.iter().map(|(id, needed)| (ptr::from_ref(*id), *needed)).unzip();
    Thing::make(|out| unsafe { ((**make).create_output_mix)(engine, out, ids.len() as u32, ids.as_ptr(), needed.as_ptr()) })
}
#[derive(Clone, Copy)]
struct Wanted { rate: u32, channels: u32, bits: u32, buffers: u32, source: u32, format: u32, sink: u32 }
const USUAL: Wanted = Wanted { rate: 48000, channels: 2, bits: 16, buffers: 2, source: ANDROID_SIMPLE_QUEUE, format: PCM, sink: OUTPUT_MIX };
fn player(make: Engine, engine: Engine, mix: Object, w: Wanted) -> Result<Thing, u32> {
    let mut queue = QueueLocator { locator_type: w.source, num_buffers: w.buffers };
    let mut format = PcmFormat { format_type: w.format, num_channels: w.channels, samples_per_sec: w.rate * 1000, bits_per_sample: w.bits, container_size: w.bits, channel_mask: 0, endianness: LITTLE_ENDIAN };
    let mut to = OutputLocator { locator_type: w.sink, output_mix: mix };
    let mut source = DataSource { locator: from_mut(&mut queue).cast(), format: from_mut(&mut format).cast() };
    let mut sink = DataSink { locator: from_mut(&mut to).cast(), format: null_mut() };
    let (ids, needed) = ([id(&SL_IID_ANDROIDSIMPLEBUFFERQUEUE) as Iid, &REVERB], [1, 0]);
    Thing::make(|out| unsafe { ((**make).create_audio_player)(engine, out, &mut source, &mut sink, 2, ids.as_ptr(), needed.as_ptr()) })
}

struct Sound { engine: Thing, mix: Thing, make: Engine, player: Thing, play: Play, queue: Queue }
impl Sound {
    fn new(wanted: Wanted) -> Self {
        let engine = engine(&[(id(&SL_IID_ENGINE), 1)]).unwrap();
        assert_eq!(engine.realize(), 0);
        let make = engine.get(id(&SL_IID_ENGINE)).unwrap();
        let mix = output(make, make, &[(&REVERB, 0)]).unwrap();
        assert_eq!(mix.realize(), 0);
        let (player, play, queue) = Self::player(make, &mix, wanted);
        Self { engine, mix, make, player, play, queue }
    }
    fn player(make: Engine, mix: &Thing, wanted: Wanted) -> (Thing, Play, Queue) {
        let player = player(make, make, mix.0, wanted).unwrap();
        assert_eq!(player.realize(), 0);
        let (play, queue) = (player.get(id(&SL_IID_PLAY)).unwrap(), player.get(id(&SL_IID_ANDROIDSIMPLEBUFFERQUEUE)).unwrap());
        (player, play, queue)
    }
    fn set(&self, state: u32) -> u32 { unsafe { ((**self.play).set_play_state)(self.play, state) } }
    fn position(&self) -> u32 { let mut out = 0; assert_eq!(unsafe { ((**self.play).get_position)(self.play, &mut out) }, 0); out }
    fn add(&self, data: &[u8]) -> u32 { add(self.queue, data) }
    fn listen(&self, function: BufferCallback) -> u32 { unsafe { ((**self.queue).register_callback)(self.queue, Some(function), 7 as *mut c_void) } }
    fn clear(&self) { assert_eq!(unsafe { ((**self.queue).clear)(self.queue) }, 0); }
    fn state(&self) -> (u32, u32) { let mut out = QueueState::default(); assert_eq!(unsafe { ((**self.queue).get_state)(self.queue, &mut out) }, 0); (out.count, out.index) }
    fn wait(&self, count: u32) { for _ in 0..2000 { if self.state().0 == count { return; } sleep(Duration::from_millis(2)); } panic!("{:?} and not {count}", self.state()); }
}
fn add(queue: Queue, data: &[u8]) -> u32 { unsafe { ((**queue).enqueue)(queue, data.as_ptr().cast(), data.len() as u32) } }

static CALLS: AtomicU32 = AtomicU32::new(0);
static NEXT: AtomicU8 = AtomicU8::new(2);
unsafe extern "C" fn count(_: Queue, context: *mut c_void) { assert_eq!(context as usize, 7); CALLS.fetch_add(1, Ordering::SeqCst); }
/// Adds the next buffer, whose bytes are all its number, up to 60 of them.
unsafe extern "C" fn more(queue: Queue, _: *mut c_void) {
    let next = NEXT.fetch_add(1, Ordering::SeqCst);
    if next < 60 { assert_eq!(add(queue, &[next; 1920]), 0); }
}
static OWN: Mutex<Option<usize>> = Mutex::new(None);
unsafe extern "C" fn end_it(_: Queue, _: *mut c_void) {
    Thing(OWN.lock().unwrap().unwrap() as Object).destroy();
    CALLS.fetch_add(1, Ordering::SeqCst);
}

/// Far more than the 512 buffers that once were the end, as each callback adds one.
fn long() {
    let sound = Sound::new(USUAL);
    assert_eq!(sound.listen(more), 0);
    for first in 0..2 { assert_eq!(sound.add(&[first; 1920]), 0); }
    assert_eq!(sound.add(&[9; 1920]), BUFFER_INSUFFICIENT);
    assert_eq!(sound.set(PLAYING), 0);
    assert_eq!(sound.listen(count), PRECONDITIONS);
    while NEXT.load(Ordering::SeqCst) < 60 { sleep(Duration::from_millis(2)); }
    sound.wait(0);
    println!("{:?} {} ms", sound.state(), sound.position());
    sound.engine.destroy();
}
fn formats() {
    for (rate, channels, size) in [(8000, 1, 2), (44100, 2, 100_000), (192_000, 1, 4086)] {
        let sound = Sound::new(Wanted { rate, channels, buffers: 255, ..USUAL });
        assert_eq!((sound.add(&[1; 3]), sound.add(&[])), (INVALID, INVALID));
        assert_eq!(sound.add(&(0..size).map(|i| i as u8).collect::<Vec<_>>()), 0);
        sound.set(PLAYING);
        sound.wait(0);
        sound.engine.destroy();
    }
}
/// Pausing, stopping and clearing, while nothing takes the sound at first.
fn control() {
    let sound = Sound::new(USUAL);
    sound.listen(count);
    sound.add(&[1; 200_000]);
    sound.add(&[2; 4]);
    sound.set(PLAYING);
    sleep(Duration::from_millis(50));
    println!("playing {:?}", sound.state());
    sound.set(PAUSED);
    sleep(Duration::from_millis(700));
    println!("paused {:?}", sound.state());
    sound.set(STOPPED);
    sleep(Duration::from_millis(50));
    println!("stopped {:?} {} ms", sound.state(), sound.position());
    sound.clear();
    println!("cleared {:?}, {} calls", sound.state(), CALLS.load(Ordering::SeqCst));
    sound.set(PLAYING);
    sound.add(&[3; 200_000]);
    sleep(Duration::from_millis(50));
    sound.clear();
    println!("now");
    sound.add(&[4; 4]);
    sound.wait(0);
    println!("again {:?}, {} calls", sound.state(), CALLS.load(Ordering::SeqCst));
    // Ends while a buffer waits.
    sound.add(&[5; 200_000]);
    sound.player.destroy();
    println!("gone {} {:?}", sound.set(PLAYING), sound.player.state());
}
/// How loud, and what kind of sound, which an app says before the player is ready.
fn loudness() {
    let engine = engine(&[]).unwrap();
    engine.realize();
    let make = engine.get(id(&SL_IID_ENGINE)).unwrap();
    let mix = output(make, make, &[]).unwrap();
    mix.realize();
    let thing = player(make, make, mix.0, Wanted { source: BUFFER_QUEUE, ..USUAL }).unwrap();
    assert_eq!(thing.get::<VolumeVtable>(id(&SL_IID_VOLUME)).err(), Some(PRECONDITIONS));
    let settings: Configuration = thing.get(id(&SL_IID_ANDROIDCONFIGURATION)).unwrap();
    let mut value = 3_u32;
    unsafe {
        let key = c"androidPlaybackStreamType".as_ptr();
        assert_eq!(((**settings).set)(settings, key, from_mut(&mut value).cast(), 4), 0);
        assert_eq!([((**settings).set)(settings, null(), from_mut(&mut value).cast(), 4), ((**settings).set)(null(), key, from_mut(&mut value).cast(), 4)], [INVALID; 2]);
        assert_eq!([((**settings).get)(settings, key, null_mut(), null_mut()), ((**settings).acquire_java)(settings, 1, null_mut())], [UNSUPPORTED; 2]);
        assert_eq!(((**settings).release_java)(settings, 1), 0);
    }
    assert_eq!(thing.realize(), 0);
    assert_eq!(thing.get::<VolumeVtable>(id(&SL_IID_RECORD)).err(), Some(UNSUPPORTED));
    let (volume, play): (Volume, Play) = (thing.get(id(&SL_IID_VOLUME)).unwrap(), thing.get(&PLAY_ID).unwrap());
    let queue: Queue = thing.get(id(&SL_IID_BUFFERQUEUE)).unwrap();
    let sound = Sound { engine, mix, make, player: thing, play, queue };
    let sample = 10000_i16.to_le_bytes().repeat(2);
    let (mut level, mut most, mut mute) = (1, 1, 1);
    unsafe {
        assert_eq!((((**volume).get_most)(volume, &mut most), most), (0, 0));
        assert_eq!([((**volume).set_level)(volume, 1), ((**volume).set_level)(null(), 0), ((**volume).get_level)(volume, null_mut()), ((**volume).get_most)(volume, null_mut()), ((**volume).set_mute)(null(), 0), ((**volume).get_mute)(volume, null_mut())], [INVALID; 6]);
        sound.set(PLAYING);
        for (wanted, quiet) in [(0, 0), (-600, 0), (-2050, 0), (-9600, 0), (i16::MIN, 0), (0, 1)] {
            assert_eq!((((**volume).set_level)(volume, wanted), ((**volume).set_mute)(volume, quiet)), (0, 0));
            assert_eq!((((**volume).get_level)(volume, &mut level), level), (0, wanted));
            assert_eq!((((**volume).get_mute)(volume, &mut mute), mute), (0, quiet));
            sound.add(&sample);
            sound.wait(0);
        }
    }
    println!("done");
}
fn from_callback() {
    let mut sound = Sound::new(USUAL);
    for turn in 1..20 {
        *OWN.lock().unwrap() = Some(sound.player.0 as usize);
        sound.listen(end_it);
        sound.add(&[1; 4]);
        sound.set(PLAYING);
        while CALLS.load(Ordering::SeqCst) < turn { std::thread::yield_now(); }
        (sound.player, sound.play, sound.queue) = Sound::player(sound.make, &sound.mix, USUAL);
        // At once, before its thread has begun.
        for _ in 0..3 { sound.player.destroy(); (sound.player, sound.play, sound.queue) = Sound::player(sound.make, &sound.mix, USUAL); }
    }
    sound.engine.destroy();
    println!("done");
}
fn refusals() {
    assert_eq!(unsafe { slCreateEngine(null_mut(), 0, null(), 0, null(), null()) }, INVALID);
    assert_eq!(engine(&[(&REVERB, 1)]).err(), Some(UNSUPPORTED));
    let mut object = null();
    assert_eq!(unsafe { slCreateEngine(&mut object, 0, null(), 1, null(), null()) }, INVALID);
    assert_eq!(unsafe { slCreateEngine(&mut object, 0, null(), 1, [null()].as_ptr(), [1].as_ptr()) }, INVALID);
    let one = engine(&[]).unwrap();
    assert_eq!(engine(&[]).err(), Some(PRECONDITIONS));
    assert_eq!(one.get::<EngineVtable>(&ENGINE_ID).err(), Some(PRECONDITIONS));
    assert_eq!(one.state(), (0, UNREALIZED));
    assert_eq!(unsafe { ((**one.0).realize)(one.0, 1) }, UNSUPPORTED);
    assert_eq!((one.realize(), one.realize(), one.state()), (0, PRECONDITIONS, (0, REALIZED)));
    assert_eq!(one.get::<EngineVtable>(&PLAY_ID).err(), Some(UNSUPPORTED));
    let make: Engine = one.get(&ENGINE_ID).unwrap();
    assert_eq!(output(make, null(), &[]).err(), Some(INVALID));
    assert_eq!(output(make, make, &[(&REVERB, 1)]).err(), Some(UNSUPPORTED));
    let mix = output(make, make, &[]).unwrap();
    assert_eq!(output(make, make, &[]).err(), Some(PRECONDITIONS));
    assert_eq!(player(make, make, mix.0, USUAL).err(), Some(PRECONDITIONS));
    assert_eq!(mix.realize(), 0);
    for (wanted, code) in [
        (Wanted { rate: 7999, ..USUAL }, UNSUPPORTED), (Wanted { rate: 192_001, ..USUAL }, UNSUPPORTED), (Wanted { channels: 0, ..USUAL }, UNSUPPORTED), (Wanted { channels: 3, ..USUAL }, UNSUPPORTED), (Wanted { bits: 8, ..USUAL }, UNSUPPORTED),
        (Wanted { source: 1, ..USUAL }, UNSUPPORTED), (Wanted { format: 1, ..USUAL }, UNSUPPORTED), (Wanted { sink: 1, ..USUAL }, UNSUPPORTED), (Wanted { buffers: 0, ..USUAL }, INVALID), (Wanted { buffers: 256, ..USUAL }, INVALID),
    ] { assert_eq!(player(make, make, mix.0, wanted).err(), Some(code)); }
    assert_eq!(player(make, make, one.0, USUAL).err(), Some(INVALID));
    assert_eq!(player(make, null(), mix.0, USUAL).err(), Some(INVALID));
    let sound = match player(make, make, mix.0, USUAL) { Ok(sound) => sound, Err(code) => { println!("no player: {code}"); return; } };
    assert_eq!(player(make, make, mix.0, USUAL).err(), Some(PRECONDITIONS));
    assert_eq!(sound.get::<PlayVtable>(&PLAY_ID).err(), Some(PRECONDITIONS));
    assert_eq!(sound.state(), (0, UNREALIZED));
    assert_eq!((sound.realize(), sound.realize(), sound.state()), (0, PRECONDITIONS, (0, REALIZED)));
    let (play, queue): (Play, Queue) = (sound.get(&PLAY_ID).unwrap(), sound.get(&QUEUE_ID).unwrap());
    unsafe {
        let mut value = 0;
        assert_eq!([((**play).set_play_state)(play, 9), ((**play).set_play_state)(null(), 1), ((**play).get_play_state)(play, null_mut()), ((**play).get_position)(play, null_mut()), ((**play).get_duration)(play, null_mut())], [INVALID; 5]);
        assert_eq!((((**play).get_play_state)(play, &mut value), value), (0, STOPPED));
        assert_eq!((((**play).get_duration)(play, &mut value), value), (0, u32::MAX));
        assert_eq!([((**queue).enqueue)(queue, null(), 4), ((**queue).enqueue)(null(), [0u8; 4].as_ptr().cast(), 4), ((**queue).clear)(null()), ((**queue).get_state)(queue, null_mut()), ((**queue).register_callback)(null(), None, null_mut())], [INVALID; 5]);
        assert_eq!([((**one.0).realize)(null(), 0), ((**one.0).get_state)(one.0, null_mut()), ((**one.0).get_interface)(one.0, null(), null_mut())], [INVALID; 3]);
        ((**one.0).destroy)(null());
    }
    mix.destroy();
    assert_eq!((sound.state().0, mix.state().0, one.state()), (PRECONDITIONS, PRECONDITIONS, (0, REALIZED)));
    one.destroy();
    engine(&[]).unwrap();
    println!("all refused");
}

fn main() {
    match env::args().nth(1).unwrap().as_str() { "long" => long(), "formats" => formats(), "control" => control(), "from-callback" => from_callback(), "loudness" => loudness(), "refusals" => refusals(), other => panic!("{other}") }
}
