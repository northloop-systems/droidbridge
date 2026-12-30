#![no_std]
//! Android's AAudio, as far as apps use it to play sound: they are asked for samples, or
//! hand them over themselves. Nothing here can record.
pub mod abi;
mod stream;
use abi::*;
use core::{ffi::{c_char, c_void, CStr}, ptr};
use ddb_system::{sleep, uptime, Block};
use stream::{Handle, Place, Samples};
pub use stream::Stream;

/// What an app wants, and a stream then has. Zero is what the app did not say.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Builder {
    pub rate: i32, pub channels: i32, pub mask: u32, pub format: i32, pub direction: i32, pub sharing: i32, pub performance: i32, pub capacity: i32,
    pub usage: i32, pub content: i32, pub callback_frames: i32,
    pub data: Option<DataCallback>, pub context: *mut c_void,
}
// SAFETY: It has numbers, and pointers that may be null.
unsafe impl ddb_system::Plain for Builder {}

/// # Safety
/// As in AAudio: `out` is null or a place for the builder.
#[no_mangle]
pub unsafe extern "C" fn AAudio_createStreamBuilder(out: *mut *mut Builder) -> i32 {
    if out.is_null() { return ERROR_NULL; }
    out.write(Block::new(1).map_or(ptr::null_mut(), Block::leak));
    if out.read().is_null() { ERROR_NO_MEMORY } else { OK }
}
/// # Safety
/// The builder is null or exists, and is not used after this.
#[no_mangle]
pub unsafe extern "C" fn AAudioStreamBuilder_delete(builder: *mut Builder) -> i32 {
    if builder.is_null() { return ERROR_NULL; }
    ddb_system::free(builder);
    OK
}

/// What an app may tell a builder that matters here.
macro_rules! setters { ($($name:ident $field:ident $kind:ty,)*) => { $(
    /// # Safety
    /// The builder is null or exists.
    #[no_mangle]
    pub unsafe extern "C" fn $name(builder: *mut Builder, value: $kind) { if let Some(builder) = builder.as_mut() { builder.$field = value; } }
)* } }
setters! {
    AAudioStreamBuilder_setSampleRate rate i32, AAudioStreamBuilder_setChannelCount channels i32, AAudioStreamBuilder_setSamplesPerFrame channels i32,
    AAudioStreamBuilder_setFormat format i32, AAudioStreamBuilder_setDirection direction i32, AAudioStreamBuilder_setSharingMode sharing i32,
    AAudioStreamBuilder_setPerformanceMode performance i32, AAudioStreamBuilder_setBufferCapacityInFrames capacity i32, AAudioStreamBuilder_setUsage usage i32,
    AAudioStreamBuilder_setContentType content i32, AAudioStreamBuilder_setFramesPerDataCallback callback_frames i32,
}
/// And what does not: there is one device, and nobody else may listen.
macro_rules! ignored { ($($name:ident $kind:ty,)*) => { $( #[no_mangle] pub extern "C" fn $name(_: *mut Builder, _: $kind) {} )* } }
ignored! {
    AAudioStreamBuilder_setDeviceId i32, AAudioStreamBuilder_setPackageName *const c_char, AAudioStreamBuilder_setAttributionTag *const c_char,
    AAudioStreamBuilder_setSpatializationBehavior i32, AAudioStreamBuilder_setIsContentSpatialized bool, AAudioStreamBuilder_setInputPreset i32,
    AAudioStreamBuilder_setAllowedCapturePolicy i32, AAudioStreamBuilder_setSessionId i32, AAudioStreamBuilder_setPrivacySensitive bool,
}
/// # Safety
/// The builder is null or exists.
#[no_mangle]
pub unsafe extern "C" fn AAudioStreamBuilder_setChannelMask(builder: *mut Builder, mask: u32) {
    if let Some(builder) = builder.as_mut() { (builder.mask, builder.channels) = (mask, mask.count_ones() as i32); }
}
/// # Safety
/// The builder is null or exists, and the function takes this context.
#[no_mangle]
pub unsafe extern "C" fn AAudioStreamBuilder_setDataCallback(builder: *mut Builder, function: Option<DataCallback>, context: *mut c_void) {
    if let Some(builder) = builder.as_mut() { (builder.data, builder.context) = (function, context); }
}
/// The device never goes away, so there is nothing to tell.
#[no_mangle]
pub extern "C" fn AAudioStreamBuilder_setErrorCallback(_: *mut Builder, _: *mut c_void, _: *mut c_void) {}

/// # Safety
/// The builder is null or exists, and `out` is null or a place for the stream.
#[no_mangle]
pub unsafe extern "C" fn AAudioStreamBuilder_openStream(builder: *const Builder, out: *mut Handle) -> i32 {
    let Some(builder) = builder.as_ref().filter(|_| !out.is_null()) else { return ERROR_NULL; };
    match stream::open(*builder) {
        Ok(handle) => { out.write(handle); OK }
        Err(error) => { out.write(ptr::null()); error }
    }
}

/// The place of an open stream, or what to answer.
fn place(handle: Handle) -> Result<&'static Place, i32> {
    if handle.is_null() { Err(ERROR_NULL) } else { stream::place(handle).ok_or(ERROR_INVALID_HANDLE) }
}
fn code(result: Result<(), i32>) -> i32 { result.err().unwrap_or(OK) }

#[no_mangle]
pub extern "C" fn AAudioStream_close(handle: Handle) -> i32 { code(place(handle).and_then(stream::close)) }
/// The rest happens when it is closed.
#[no_mangle]
pub extern "C" fn AAudioStream_release(handle: Handle) -> i32 { AAudioStream_requestStop(handle) }
#[no_mangle]
pub extern "C" fn AAudioStream_requestStart(handle: Handle) -> i32 { code(place(handle).and_then(|place| stream::set(place, STARTED))) }
#[no_mangle]
pub extern "C" fn AAudioStream_requestPause(handle: Handle) -> i32 { code(place(handle).and_then(|place| stream::set(place, PAUSED))) }
#[no_mangle]
pub extern "C" fn AAudioStream_requestStop(handle: Handle) -> i32 { code(place(handle).and_then(|place| stream::set(place, STOPPED))) }
/// What was handed over already plays at once, so there is nothing to forget.
#[no_mangle]
pub extern "C" fn AAudioStream_requestFlush(handle: Handle) -> i32 {
    code(place(handle).and_then(|place| if place.lock().state == STARTED { Err(ERROR_INVALID_STATE) } else { stream::set(place, FLUSHED) }))
}
#[no_mangle]
pub extern "C" fn AAudioStream_getState(handle: Handle) -> i32 { place(handle).map_or(UNINITIALIZED, |place| place.lock().state) }
/// # Safety
/// `next` is null or a place for the state.
#[no_mangle]
pub unsafe extern "C" fn AAudioStream_waitForStateChange(handle: Handle, from: i32, next: *mut i32, timeout: i64) -> i32 {
    let place = match place(handle) { Ok(place) => place, Err(error) => return error };
    let end = uptime().saturating_add(timeout);
    loop {
        let state = place.lock().state;
        if !next.is_null() { next.write(state); }
        if state != from { return OK; }
        if uptime() >= end { return ERROR_TIMEOUT; }
        sleep(2_000_000);
    }
}

/// # Safety
/// The buffer is null or has that many frames of the stream.
#[no_mangle]
pub unsafe extern "C" fn AAudioStream_write(handle: Handle, buffer: *const c_void, frames: i32, timeout: i64) -> i32 {
    let place = match place(handle) { Ok(place) => place, Err(error) => return error };
    if buffer.is_null() { return ERROR_NULL; }
    if !(0..=1 << 22).contains(&frames) { return ERROR_ILLEGAL_ARGUMENT; }
    let (settings, number) = { let stream = place.lock(); (stream.settings, stream.number) };
    if settings.data.is_some() { return ERROR_INVALID_STATE; }
    let samples = Samples::new(buffer, frames as usize * settings.channels as usize, settings.format);
    stream::send(place, number, &samples, Some(uptime().saturating_add(timeout))) as i32
}
#[no_mangle]
pub extern "C" fn AAudioStream_read(_: Handle, _: *mut c_void, _: i32, _: i64) -> i32 { ERROR_INVALID_STATE }

macro_rules! getters { ($($name:ident $kind:ty: $stream:ident $value:expr;)*) => { $(
    #[no_mangle]
    pub extern "C" fn $name(handle: Handle) -> $kind { place(handle).map_or(0, |place| { let $stream = place.lock(); $value }) }
)* } }
getters! {
    AAudioStream_getSampleRate i32: it it.settings.rate;
    AAudioStream_getChannelCount i32: it it.settings.channels;
    AAudioStream_getSamplesPerFrame i32: it it.settings.channels;
    AAudioStream_getChannelMask u32: it it.settings.mask;
    AAudioStream_getFormat i32: it it.settings.format;
    AAudioStream_getHardwareSampleRate i32: it it.settings.rate;
    AAudioStream_getHardwareChannelCount i32: it it.settings.channels;
    AAudioStream_getHardwareFormat i32: it it.settings.format;
    AAudioStream_getPerformanceMode i32: it it.settings.performance;
    AAudioStream_getUsage i32: it it.settings.usage;
    AAudioStream_getContentType i32: it it.settings.content;
    AAudioStream_getFramesPerDataCallback i32: it it.settings.callback_frames;
    AAudioStream_getFramesPerBurst i32: it it.burst;
    AAudioStream_getBufferCapacityInFrames i32: it it.settings.capacity;
    AAudioStream_getBufferSizeInFrames i32: it it.size;
    AAudioStream_getFramesWritten i64: it it.frames;
    AAudioStream_getFramesRead i64: it it.frames;
}
#[no_mangle]
pub extern "C" fn AAudioStream_setBufferSizeInFrames(handle: Handle, frames: i32) -> i32 {
    match place(handle) {
        Ok(place) => { let mut stream = place.lock(); stream.size = frames.clamp(stream.burst, stream.settings.capacity); stream.size }
        Err(error) => error,
    }
}

/// The same for each stream.
macro_rules! constants { ($($name:ident $value:expr,)*) => { $( #[no_mangle] pub extern "C" fn $name(_: Handle) -> i32 { $value } )* } }
constants! {
    AAudioStream_getXRunCount 0, AAudioStream_getDeviceId 1, AAudioStream_getSharingMode SHARED, AAudioStream_getDirection OUTPUT, AAudioStream_getSessionId -1,
    AAudioStream_getSpatializationBehavior 2, AAudioStream_getInputPreset 6, AAudioStream_getAllowedCapturePolicy 3,
}
#[no_mangle]
pub extern "C" fn AAudioStream_isContentSpatialized(_: Handle) -> bool { false }
#[no_mangle]
pub extern "C" fn AAudioStream_isPrivacySensitive(_: Handle) -> bool { false }
/// Nobody here knows when a frame is heard, which AAudio lets a stream say.
#[no_mangle]
pub extern "C" fn AAudioStream_getTimestamp(_: Handle, _: i32, _: *mut i64, _: *mut i64) -> i32 { ERROR_INVALID_STATE }

fn name(names: &[(i32, &'static CStr)], value: i32) -> *const c_char { names.iter().find(|name| name.0 == value).map_or(c"Unrecognized", |name| name.1).as_ptr() }
#[no_mangle]
pub extern "C" fn AAudio_convertResultToText(result: i32) -> *const c_char { name(&RESULTS, result) }
#[no_mangle]
pub extern "C" fn AAudio_convertStreamStateToText(state: i32) -> *const c_char { name(&STATES, state) }
