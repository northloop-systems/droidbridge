//! An app that plays sound as Android's examples do. What it sees goes to its output.
#![allow(clippy::undocumented_unsafe_blocks)] // Each only calls what the library gave, as a C program does.
use ddb_aaudio::{abi::*, *};
use std::{env, ffi::{c_void, CStr}, ptr::{null, null_mut}, sync::atomic::{AtomicI32, AtomicPtr, Ordering::SeqCst}, thread::sleep, time::{Duration, Instant}};

type Handle = *const ddb_system::Mutex<Stream>;
static CALLS: AtomicI32 = AtomicI32::new(0);

fn builder(rate: i32, channels: i32, format: i32) -> *mut Builder {
    let mut builder = null_mut();
    unsafe {
        assert_eq!(AAudio_createStreamBuilder(&mut builder), OK);
        AAudioStreamBuilder_setSampleRate(builder, rate);
        AAudioStreamBuilder_setChannelCount(builder, channels);
        AAudioStreamBuilder_setFormat(builder, format);
    }
    builder
}
fn open(builder: *mut Builder) -> Result<Handle, i32> {
    let mut stream = 1 as Handle;
    let code = unsafe { AAudioStreamBuilder_openStream(builder, &mut stream) };
    assert_eq!(unsafe { AAudioStreamBuilder_delete(builder) }, OK);
    if code == OK { Ok(stream) } else { assert!(stream.is_null()); Err(code) }
}
fn asked(function: DataCallback, context: *mut c_void, frames: i32) -> Handle {
    let builder = builder(48000, 2, FORMAT_FLOAT);
    unsafe { AAudioStreamBuilder_setDataCallback(builder, Some(function), context); AAudioStreamBuilder_setFramesPerDataCallback(builder, frames); }
    open(builder).unwrap()
}
fn wait(calls: i32) { while CALLS.load(SeqCst) < calls { sleep(Duration::from_millis(1)); } }

/// Each call has its own number as its samples, and the tenth is the last.
unsafe extern "C" fn count(_: Handle, context: *mut c_void, data: *mut c_void, frames: i32) -> i32 {
    assert_eq!((context as usize, frames), (7, 240));
    let call = CALLS.fetch_add(1, SeqCst) + 1;
    std::slice::from_raw_parts_mut(data.cast::<f32>(), 480).fill(call as f32 / 100.);
    i32::from(call == 10)
}
unsafe extern "C" fn silence(_: Handle, _: *mut c_void, _: *mut c_void, _: i32) -> i32 { CALLS.fetch_add(1, SeqCst); 0 }
static SEEN: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
unsafe extern "C" fn closes(stream: Handle, _: *mut c_void, _: *mut c_void, _: i32) -> i32 {
    assert_eq!((AAudioStream_requestStop(stream), AAudioStream_close(stream)), (OK, OK));
    SEEN.store(stream as *mut c_void, SeqCst);
    0
}
unsafe extern "C" fn slow(_: Handle, _: *mut c_void, _: *mut c_void, _: i32) -> i32 {
    CALLS.store(1, SeqCst);
    sleep(Duration::from_millis(100));
    CALLS.store(2, SeqCst);
    0
}

fn callback() {
    let stream = asked(count, 7 as *mut c_void, 240);
    println!("{} {}", AAudioStream_getState(stream), AAudioStream_getFramesPerDataCallback(stream));
    sleep(Duration::from_millis(30));
    assert_eq!(CALLS.load(SeqCst), 0);
    assert_eq!(AAudioStream_requestStart(stream), OK);
    let mut state = 0;
    assert_eq!(unsafe { AAudioStream_waitForStateChange(stream, STARTED, &mut state, 10_000_000_000) }, OK);
    println!("{state} after {} calls, {} frames", CALLS.load(SeqCst), AAudioStream_getFramesWritten(stream));
    assert_eq!(unsafe { AAudioStream_waitForStateChange(stream, STOPPED, &mut state, 5_000_000) }, ERROR_TIMEOUT);
    assert_eq!(AAudioStream_close(stream), OK);
    assert_eq!(AAudioStream_close(stream), ERROR_INVALID_HANDLE);
}
fn written() {
    for (rate, channels, count) in [(8000, 1, 1), (44100, 2, 12345), (192_000, 8, 700)] {
        let stream = open(builder(rate, channels, FORMAT_I16)).unwrap();
        assert_eq!((AAudioStream_getSampleRate(stream), AAudioStream_getChannelCount(stream), AAudioStream_getFormat(stream)), (rate, channels, FORMAT_I16));
        AAudioStream_requestStart(stream);
        let samples: Vec<i16> = (0..count * channels).map(|i| i as i16).collect();
        assert_eq!(unsafe { AAudioStream_write(stream, samples.as_ptr().cast(), count, 10_000_000_000) }, count);
        assert_eq!(AAudioStream_getFramesRead(stream), i64::from(count));
        AAudioStream_close(stream);
    }
    let stream = open(builder(16000, 1, FORMAT_FLOAT)).unwrap();
    AAudioStream_requestStart(stream);
    let samples = [0_f32, 0.5, -0.5, 1., -1., 2., -2., f32::NAN];
    assert_eq!(unsafe { AAudioStream_write(stream, samples.as_ptr().cast(), 8, 10_000_000_000) }, 8);
}
fn control() {
    let stream = asked(silence, null_mut(), 0);
    AAudioStream_requestPause(stream);
    assert_eq!(AAudioStream_getState(stream), OPEN);
    AAudioStream_requestStart(stream);
    wait(3);
    assert_eq!(AAudioStream_requestFlush(stream), ERROR_INVALID_STATE);
    for (stop, state) in [(AAudioStream_requestPause as extern "C" fn(Handle) -> i32, PAUSED), (AAudioStream_requestFlush, FLUSHED), (AAudioStream_requestStop, STOPPED), (AAudioStream_release, STOPPED)] {
        assert_eq!((stop(stream), AAudioStream_getState(stream)), (OK, state));
        let calls = CALLS.load(SeqCst);
        sleep(Duration::from_millis(30));
        assert_eq!(CALLS.load(SeqCst), calls);
    }
    AAudioStream_requestStart(stream);
    wait(CALLS.load(SeqCst) + 3);
    AAudioStream_close(stream);
    // Whoever stops a stream waits for the app's function.
    CALLS.store(0, SeqCst);
    let stream = asked(slow, null_mut(), 0);
    AAudioStream_requestStart(stream);
    wait(1);
    AAudioStream_requestStop(stream);
    assert_eq!(CALLS.load(SeqCst), 2);
    AAudioStream_close(stream);
    // Nothing is taken from an app whose stream is paused.
    let stream = open(builder(0, 0, 0)).unwrap();
    AAudioStream_requestStart(stream);
    AAudioStream_requestPause(stream);
    let start = Instant::now();
    assert_eq!(unsafe { AAudioStream_write(stream, [0_i16; 2].as_ptr().cast(), 1, 20_000_000) }, 0);
    assert!(start.elapsed() >= Duration::from_millis(20));
    println!("done");
}
fn from_callback() {
    let stream = asked(closes, null_mut(), 0);
    AAudioStream_requestStart(stream);
    while SEEN.load(SeqCst).is_null() { sleep(Duration::from_millis(1)); }
    assert_eq!((SEEN.load(SeqCst) as Handle, AAudioStream_getState(stream)), (stream, UNINITIALIZED));
    // Its place is free again.
    let all: Vec<Handle> = (0..8).map(|_| asked(silence, null_mut(), 0)).collect();
    assert_eq!(open(builder(0, 0, 0)), Err(ERROR_NO_FREE_HANDLES));
    for &each in &all { AAudioStream_requestStart(each); }
    wait(16);
    for each in all { assert_eq!(AAudioStream_close(each), OK); }
    println!("done");
}
fn defaults() {
    let builder = builder(0, 0, 0);
    unsafe {
        AAudioStreamBuilder_setPerformanceMode(builder, 12); AAudioStreamBuilder_setSharingMode(builder, 0); AAudioStreamBuilder_setUsage(builder, 14);
        AAudioStreamBuilder_setContentType(builder, 4); AAudioStreamBuilder_setDirection(builder, OUTPUT); AAudioStreamBuilder_setBufferCapacityInFrames(builder, 1);
    }
    AAudioStreamBuilder_setDeviceId(builder, 3);
    AAudioStreamBuilder_setErrorCallback(builder, null_mut(), null_mut());
    let it = open(builder).unwrap();
    println!("{} Hz, {} channels ({}, {}), format {}", AAudioStream_getSampleRate(it), AAudioStream_getChannelCount(it), AAudioStream_getSamplesPerFrame(it), AAudioStream_getChannelMask(it), AAudioStream_getFormat(it));
    println!("{} mode, {} usage, {} content, {} shared, {} direction", AAudioStream_getPerformanceMode(it), AAudioStream_getUsage(it), AAudioStream_getContentType(it), AAudioStream_getSharingMode(it), AAudioStream_getDirection(it));
    println!("{} of {}, {} at once, {} lost", AAudioStream_getBufferSizeInFrames(it), AAudioStream_getBufferCapacityInFrames(it), AAudioStream_getFramesPerBurst(it), AAudioStream_getXRunCount(it));
    println!("{} {} {}", AAudioStream_setBufferSizeInFrames(it, 1), AAudioStream_setBufferSizeInFrames(it, 1000), AAudioStream_setBufferSizeInFrames(it, 1 << 30));
}
fn refusals() {
    let mut out = null();
    unsafe {
        assert_eq!((AAudio_createStreamBuilder(null_mut()), AAudioStreamBuilder_delete(null_mut()), AAudioStreamBuilder_openStream(null(), &mut out)), (ERROR_NULL, ERROR_NULL, ERROR_NULL));
        AAudioStreamBuilder_setSampleRate(null_mut(), 1);
    }
    for (rate, channels, format, code) in [(7999, 2, 1, ERROR_INVALID_RATE), (192_001, 2, 1, ERROR_INVALID_RATE), (48000, 9, 1, ERROR_OUT_OF_RANGE), (48000, -1, 1, ERROR_OUT_OF_RANGE), (48000, 2, 3, ERROR_INVALID_FORMAT)] {
        assert_eq!(open(builder(rate, channels, format)), Err(code), "{rate} {channels} {format}");
    }
    let records = builder(0, 0, 0);
    unsafe { AAudioStreamBuilder_setDirection(records, 1); }
    assert_eq!(open(records), Err(ERROR_UNAVAILABLE));
    assert_eq!((AAudioStream_requestStart(null()), AAudioStream_requestStart(8 as Handle), AAudioStream_getSampleRate(null())), (ERROR_NULL, ERROR_INVALID_HANDLE, 0));
    for (text, seen) in [(AAudio_convertResultToText(ERROR_TIMEOUT), "AAUDIO_ERROR_TIMEOUT"), (AAudio_convertStreamStateToText(PAUSED), "AAUDIO_STREAM_STATE_PAUSED"), (AAudio_convertResultToText(5), "Unrecognized")] {
        assert_eq!(unsafe { CStr::from_ptr(text) }.to_str(), Ok(seen));
    }
    match open(builder(0, 0, 0)) {
        Err(code) => println!("no player: {code}"),
        Ok(stream) => {
            assert_eq!(unsafe { AAudioStream_write(stream, null(), 1, 0) }, ERROR_NULL);
            assert_eq!(unsafe { AAudioStream_write(stream, [0_i16; 2].as_ptr().cast(), -1, 0) }, ERROR_ILLEGAL_ARGUMENT);
            assert_eq!(AAudioStream_read(stream, null_mut(), 0, 0), ERROR_INVALID_STATE);
            let other = asked(silence, null_mut(), 0);
            assert_eq!(unsafe { AAudioStream_write(other, [0_f32; 2].as_ptr().cast(), 1, 0) }, ERROR_INVALID_STATE);
            println!("all refused");
        }
    }
}

fn main() {
    match env::args().nth(1).as_deref() {
        Some("callback") => callback(), Some("written") => written(), Some("control") => control(), Some("from-callback") => from_callback(),
        Some("defaults") => defaults(), Some("refusals") => refusals(), other => panic!("{other:?}"),
    }
}
