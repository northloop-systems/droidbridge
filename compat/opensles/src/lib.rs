#![no_std]
//! Android's OpenSL ES, as far as games use it to play sound: an engine, an output and
//! one player, to which the app gives buffers of 16-bit samples. Apps that record, or
//! that play several sounds at once without mixing them, find that unsupported.
pub mod abi;
mod player;
use abi::*;
use core::{ffi::{c_char, c_void}, ptr};
use ddb_system::Mutex;
use player::{Callback, Player, MAX_BUFFERS, MAX_BYTES};

/// A pointer that never changes, to something that never changes.
#[repr(transparent)]
pub struct Fixed<T: 'static>(&'static T);
#[no_mangle] pub static SL_IID_ENGINE: Fixed<InterfaceId> = Fixed(&ENGINE_ID);
#[no_mangle] pub static SL_IID_PLAY: Fixed<InterfaceId> = Fixed(&PLAY_ID);
#[no_mangle] pub static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: Fixed<InterfaceId> = Fixed(&QUEUE_ID);
#[no_mangle] pub static SL_IID_BUFFERQUEUE: Fixed<InterfaceId> = Fixed(&STANDARD_QUEUE_ID);
#[no_mangle] pub static SL_IID_VOLUME: Fixed<InterfaceId> = Fixed(&VOLUME_ID);
#[no_mangle] pub static SL_IID_ANDROIDCONFIGURATION: Fixed<InterfaceId> = Fixed(&CONFIGURATION_ID);
/// No object has this one, but some apps play nothing if they cannot find its name.
#[no_mangle] pub static SL_IID_RECORD: Fixed<InterfaceId> = Fixed(&RECORD_ID);

static OBJECT_TABLE: ObjectVtable = ObjectVtable {
    realize, get_state, get_interface, destroy, resume: None, register_callback: None, abort_async: None,
    set_priority: None, get_priority: None, set_loss_of_control: None,
};
static ENGINE_TABLE: EngineVtable = EngineVtable {
    create_audio_player, create_output_mix, create_led: None, create_vibra: None, create_recorder: None,
    create_midi: None, create_listener: None, create_3dgroup: None, create_metadata: None, create_extension: None,
    query_num_interfaces: None, query_interfaces: None, query_num_extensions: None, query_extension: None,
    is_extension_supported: None,
};
static PLAY_TABLE: PlayVtable = PlayVtable {
    set_play_state, get_play_state, get_position, get_duration, register_callback: None, set_mask: None,
    get_mask: None, set_marker: None, clear_marker: None, get_marker: None, set_period: None, get_period: None,
};
static QUEUE_TABLE: QueueVtable = QueueVtable { enqueue, clear, get_state: queue_state, register_callback };
static VOLUME_TABLE: VolumeVtable = VolumeVtable {
    set_level, get_level, get_most, set_mute, get_mute, enable_stereo: None, is_enabled_stereo: None, set_stereo: None, get_stereo: None,
};
static CONFIGURATION_TABLE: ConfigurationVtable = ConfigurationVtable { set: configure, get: configuration, acquire_java, release_java };
/// The app knows an object by the address of a pointer to its functions.
static OBJECTS: [Fixed<ObjectVtable>; 3] = [const { Fixed(&OBJECT_TABLE) }; 3];
static ENGINE: Fixed<EngineVtable> = Fixed(&ENGINE_TABLE);
static PLAY: Fixed<PlayVtable> = Fixed(&PLAY_TABLE);
static QUEUE: Fixed<QueueVtable> = Fixed(&QUEUE_TABLE);
static VOLUME: Fixed<VolumeVtable> = Fixed(&VOLUME_TABLE);
static CONFIGURATION: Fixed<ConfigurationVtable> = Fixed(&CONFIGURATION_TABLE);
fn address<T>(of: &'static Fixed<T>) -> *const *const T { ptr::from_ref(of).cast() }

#[derive(Clone, Copy, PartialEq)]
enum Kind { Engine, Output, Player }
fn kind(object: Object) -> Option<Kind> {
    [Kind::Engine, Kind::Output, Kind::Player].into_iter().find(|&kind| address(&OBJECTS[kind as usize]) == object)
}

/// Whether the engine and the output exist, and are ready: zero, `UNREALIZED` or `REALIZED`.
static STATES: Mutex<[u32; 2]> = Mutex::new([0; 2]);

/// If all interfaces that the app cannot do without are among these.
unsafe fn has_all(count: u32, ids: *const Iid, required: *const u32, known: &[InterfaceId]) -> Result<(), ResultCode> {
    if count == 0 { return Ok(()); }
    if ids.is_null() || required.is_null() { return Err(INVALID); }
    for i in 0..count as usize {
        let id = ids.add(i).read();
        if id.is_null() { return Err(INVALID); }
        if required.add(i).read() != 0 && !known.contains(&*id) { return Err(UNSUPPORTED); }
    }
    Ok(())
}
fn code(result: Result<(), ResultCode>) -> ResultCode { result.err().unwrap_or(SUCCESS) }

/// # Safety
/// As in OpenSL ES: `out` is null or a place for the object, and each list has as many
/// members as its number says.
#[no_mangle]
pub unsafe extern "C" fn slCreateEngine(out: *mut Object, _options: u32, _: *const EngineOption, count: u32, ids: *const Iid, required: *const u32) -> ResultCode {
    if out.is_null() { return INVALID; }
    out.write(ptr::null());
    code(has_all(count, ids, required, &[ENGINE_ID]).and_then(|()| {
        let mut states = STATES.lock();
        // Android has one engine too.
        if states[0] != 0 { return Err(PRECONDITIONS); }
        states[0] = UNREALIZED;
        out.write(address(&OBJECTS[Kind::Engine as usize]));
        Ok(())
    }))
}

unsafe extern "C" fn realize(object: Object, asynchronous: u32) -> ResultCode {
    let Some(kind) = kind(object) else { return INVALID; };
    if asynchronous != 0 { return UNSUPPORTED; }
    if kind == Kind::Player { return player::with(|player| if player.realized { Err(PRECONDITIONS) } else { player.realized = true; Ok(()) }); }
    let state = &mut STATES.lock()[kind as usize];
    if *state != UNREALIZED { return PRECONDITIONS; }
    *state = REALIZED;
    SUCCESS
}
unsafe extern "C" fn get_state(object: Object, out: *mut u32) -> ResultCode {
    let Some(kind) = kind(object).filter(|_| !out.is_null()) else { return INVALID; };
    if kind == Kind::Player { return player::with(|player| { out.write(if player.realized { REALIZED } else { UNREALIZED }); Ok(()) }); }
    let state = STATES.lock()[kind as usize];
    if state == 0 { return PRECONDITIONS; }
    out.write(state);
    SUCCESS
}
unsafe extern "C" fn get_interface(object: Object, id: Iid, out: *mut c_void) -> ResultCode {
    let Some(kind) = kind(object).filter(|_| !out.is_null() && !id.is_null()) else { return INVALID; };
    let out = out.cast::<*const c_void>();
    out.write(ptr::null());
    // An app says how it wants to play before the player is ready.
    let early = *id == CONFIGURATION_ID;
    let ready = if kind == Kind::Player { player::with(|player| if player.realized || early { Ok(()) } else { Err(PRECONDITIONS) }) == SUCCESS } else { STATES.lock()[kind as usize] == REALIZED };
    if !ready { return PRECONDITIONS; }
    out.write(match (kind, *id) {
        (Kind::Engine, ENGINE_ID) => address(&ENGINE).cast(),
        (Kind::Player, PLAY_ID) => address(&PLAY).cast(),
        (Kind::Player, QUEUE_ID | STANDARD_QUEUE_ID) => address(&QUEUE).cast(),
        (Kind::Player, VOLUME_ID) => address(&VOLUME).cast(),
        (Kind::Player, CONFIGURATION_ID) => address(&CONFIGURATION).cast(),
        _ => return UNSUPPORTED,
    });
    SUCCESS
}
unsafe extern "C" fn destroy(object: Object) {
    let Some(kind) = kind(object) else { return; };
    // Without its engine or its output there is no player.
    player::destroy();
    match kind { Kind::Engine => *STATES.lock() = [0; 2], Kind::Output => STATES.lock()[1] = 0, Kind::Player => {} }
}

unsafe extern "C" fn create_output_mix(engine: Engine, out: *mut Object, count: u32, ids: *const Iid, required: *const u32) -> ResultCode {
    if out.is_null() { return INVALID; }
    out.write(ptr::null());
    if engine != address(&ENGINE) { return INVALID; }
    code(has_all(count, ids, required, &[]).and_then(|()| {
        let mut states = STATES.lock();
        if *states != [REALIZED, 0] { return Err(PRECONDITIONS); }
        states[1] = UNREALIZED;
        out.write(address(&OBJECTS[Kind::Output as usize]));
        Ok(())
    }))
}

/// What the source and the sink ask for, if it is supported.
unsafe fn read_player(source: *const DataSource, sink: *const DataSink) -> Result<Player, ResultCode> {
    let (source, sink) = (source.as_ref().ok_or(INVALID)?, sink.as_ref().ok_or(INVALID)?);
    if source.locator.is_null() || source.format.is_null() || sink.locator.is_null() { return Err(INVALID); }
    // Each of these starts with its kind.
    if ![ANDROID_SIMPLE_QUEUE, BUFFER_QUEUE].contains(&source.locator.cast::<u32>().read()) || source.format.cast::<u32>().read() != PCM || sink.locator.cast::<u32>().read() != OUTPUT_MIX { return Err(UNSUPPORTED); }
    let format = source.format.cast::<PcmFormat>().read();
    let rate = format.samples_per_sec / 1000;
    if !(8000..=192_000).contains(&rate) || !(1..=2).contains(&format.num_channels) || (format.bits_per_sample, format.container_size, format.endianness) != (16, 16, LITTLE_ENDIAN) { return Err(UNSUPPORTED); }
    let capacity = source.locator.cast::<QueueLocator>().read().num_buffers as usize;
    if !(1..=MAX_BUFFERS).contains(&capacity) || sink.locator.cast::<OutputLocator>().read().output_mix != address(&OBJECTS[Kind::Output as usize]) { return Err(INVALID); }
    Ok(Player::new(rate, format.num_channels, capacity))
}
unsafe extern "C" fn create_audio_player(engine: Engine, out: *mut Object, source: *mut DataSource, sink: *mut DataSink, count: u32, ids: *const Iid, required: *const u32) -> ResultCode {
    if out.is_null() { return INVALID; }
    out.write(ptr::null());
    if engine != address(&ENGINE) { return INVALID; }
    code(has_all(count, ids, required, &[PLAY_ID, QUEUE_ID, STANDARD_QUEUE_ID, VOLUME_ID, CONFIGURATION_ID]).and_then(|()| {
        let player = read_player(source, sink)?;
        if *STATES.lock() != [REALIZED; 2] { return Err(PRECONDITIONS); }
        player::start(player)?;
        out.write(address(&OBJECTS[Kind::Player as usize]));
        Ok(())
    }))
}

unsafe extern "C" fn set_play_state(play: Play, state: u32) -> ResultCode {
    if play != address(&PLAY) || ![STOPPED, PAUSED, PLAYING].contains(&state) { return INVALID; }
    player::ready(|player| { player.set(state); Ok(()) })
}
unsafe extern "C" fn get_play_state(play: Play, out: *mut u32) -> ResultCode {
    if play != address(&PLAY) || out.is_null() { return INVALID; }
    player::ready(|player| { out.write(player.state); Ok(()) })
}
unsafe extern "C" fn get_duration(play: Play, out: *mut u32) -> ResultCode {
    if play != address(&PLAY) || out.is_null() { return INVALID; }
    // Nobody knows how much the app will still add.
    player::ready(|_| { out.write(u32::MAX); Ok(()) })
}
unsafe extern "C" fn get_position(play: Play, out: *mut u32) -> ResultCode {
    if play != address(&PLAY) || out.is_null() { return INVALID; }
    player::ready(|player| { out.write(player.milliseconds()); Ok(()) })
}

unsafe extern "C" fn enqueue(queue: Queue, data: *const c_void, size: u32) -> ResultCode {
    let size = size as usize;
    if queue != address(&QUEUE) || data.is_null() || !(1..=MAX_BYTES).contains(&size) { return INVALID; }
    let data = core::slice::from_raw_parts(data.cast(), size);
    player::ready(|player| player.add(data))
}
unsafe extern "C" fn clear(queue: Queue) -> ResultCode {
    if queue != address(&QUEUE) { return INVALID; }
    player::ready(|player| { player.clear(); Ok(()) })
}
unsafe extern "C" fn queue_state(queue: Queue, out: *mut QueueState) -> ResultCode {
    if queue != address(&QUEUE) || out.is_null() { return INVALID; }
    player::ready(|player| { out.write(player.queue()); Ok(()) })
}
unsafe extern "C" fn register_callback(queue: Queue, function: Option<BufferCallback>, context: *mut c_void) -> ResultCode {
    if queue != address(&QUEUE) { return INVALID; }
    player::ready(|player| {
        if player.state != STOPPED { return Err(PRECONDITIONS); }
        player.callback = function.map(|function| Callback { function, context });
        Ok(())
    })
}

unsafe extern "C" fn set_level(volume: Volume, level: i16) -> ResultCode {
    if volume != address(&VOLUME) || level > 0 { return INVALID; }
    player::ready(|player| { player.level = level; Ok(()) })
}
unsafe extern "C" fn get_level(volume: Volume, out: *mut i16) -> ResultCode {
    if volume != address(&VOLUME) || out.is_null() { return INVALID; }
    player::ready(|player| { out.write(player.level); Ok(()) })
}
unsafe extern "C" fn get_most(volume: Volume, out: *mut i16) -> ResultCode {
    if volume != address(&VOLUME) || out.is_null() { return INVALID; }
    out.write(0);
    SUCCESS
}
unsafe extern "C" fn set_mute(volume: Volume, mute: u32) -> ResultCode {
    if volume != address(&VOLUME) { return INVALID; }
    player::ready(|player| { player.mute = mute != 0; Ok(()) })
}
unsafe extern "C" fn get_mute(volume: Volume, out: *mut u32) -> ResultCode {
    if volume != address(&VOLUME) || out.is_null() { return INVALID; }
    player::ready(|player| { out.write(player.mute.into()); Ok(()) })
}

/// What kind of sound it is, or how soon it must be heard, changes nothing here.
unsafe extern "C" fn configure(it: Configuration, key: *const c_char, value: *const c_void, _size: u32) -> ResultCode {
    if it != address(&CONFIGURATION) || key.is_null() || value.is_null() { INVALID } else { SUCCESS }
}
unsafe extern "C" fn configuration(_: Configuration, _: *const c_char, _: *mut u32, _: *mut c_void) -> ResultCode { UNSUPPORTED }
unsafe extern "C" fn acquire_java(_: Configuration, _: u32, _: *mut *mut c_void) -> ResultCode { UNSUPPORTED }
unsafe extern "C" fn release_java(_: Configuration, _: u32) -> ResultCode { SUCCESS }
