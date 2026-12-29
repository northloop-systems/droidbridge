//! Decoding sound and video. Nothing can be decoded, which apps must expect: a file has no
//! tracks, there is no codec for any type, and what needs one of them fails.
use crate::Format;
use core::{ffi::{c_char, c_void}, ptr};
use ddb_system::{free, Block};

const UNKNOWN: i32 = -10_000;
const UNSUPPORTED: i32 = -10_002;

/// Something that exists but has nothing in it.
pub type Empty = *mut u8;
fn empty() -> Empty { Block::new(1).map_or(ptr::null_mut(), Block::leak) }

#[no_mangle]
pub extern "C" fn AMediaExtractor_new() -> Empty { empty() }
/// # Safety
/// It is null or comes from `AMediaExtractor_new`, and is not used after this.
#[no_mangle]
pub unsafe extern "C" fn AMediaExtractor_delete(extractor: Empty) -> i32 {
    // SAFETY: The caller promises this.
    unsafe { free(extractor); }
    0
}
#[no_mangle]
pub extern "C" fn AMediaDataSource_new() -> Empty { empty() }
/// # Safety
/// It is null or comes from `AMediaDataSource_new`, and is not used after this.
#[no_mangle]
pub unsafe extern "C" fn AMediaDataSource_delete(source: Empty) {
    // SAFETY: The caller promises this.
    unsafe { free(source); }
}

/// No app has one of these.
pub type Codec = *mut c_void;

/// Functions that always give the same answer.
macro_rules! answers {
    ($($name:ident($($type:ty),*) -> $result:ty = $answer:expr;)*) => { $(#[no_mangle] pub extern "C" fn $name($(_: $type),*) -> $result { $answer })* };
}
answers! {
    AMediaDataSource_setUserdata(Empty, *mut c_void) -> () = ();
    AMediaDataSource_setReadAt(Empty, *mut c_void) -> () = ();
    AMediaDataSource_setGetSize(Empty, *mut c_void) -> () = ();
    AMediaDataSource_setClose(Empty, *mut c_void) -> () = ();
    AMediaExtractor_setDataSource(Empty, *const c_char) -> i32 = UNSUPPORTED;
    AMediaExtractor_setDataSourceFd(Empty, i32, i64, i64) -> i32 = UNSUPPORTED;
    AMediaExtractor_setDataSourceCustom(Empty, Empty) -> i32 = UNSUPPORTED;
    AMediaExtractor_getTrackCount(Empty) -> usize = 0;
    AMediaExtractor_getTrackFormat(Empty, usize) -> Format = ptr::null_mut();
    AMediaExtractor_getFileFormat(Empty) -> Format = ptr::null_mut();
    AMediaExtractor_selectTrack(Empty, usize) -> i32 = UNKNOWN;
    AMediaExtractor_unselectTrack(Empty, usize) -> i32 = UNKNOWN;
    AMediaExtractor_seekTo(Empty, i64, u32) -> i32 = UNKNOWN;
    AMediaExtractor_advance(Empty) -> bool = false;
    AMediaExtractor_readSampleData(Empty, *mut u8, usize) -> isize = -1;
    AMediaExtractor_getSampleSize(Empty) -> isize = -1;
    AMediaExtractor_getSampleFlags(Empty) -> u32 = u32::MAX;
    AMediaExtractor_getSampleTrackIndex(Empty) -> i32 = -1;
    AMediaExtractor_getSampleTime(Empty) -> i64 = -1;
    AMediaExtractor_getCachedDuration(Empty) -> i64 = -1;
    AMediaExtractor_getSampleFormat(Empty, Format) -> i32 = UNKNOWN;
    AMediaExtractor_getSampleCryptoInfo(Empty) -> *mut c_void = ptr::null_mut();
    AMediaExtractor_getPsshInfo(Empty) -> *mut c_void = ptr::null_mut();
    AMediaCodec_createCodecByName(*const c_char) -> Codec = ptr::null_mut();
    AMediaCodec_createDecoderByType(*const c_char) -> Codec = ptr::null_mut();
    AMediaCodec_createEncoderByType(*const c_char) -> Codec = ptr::null_mut();
    AMediaCodec_delete(Codec) -> i32 = 0;
    AMediaCodec_configure(Codec, Format, *mut c_void, *mut c_void, u32) -> i32 = UNKNOWN;
    AMediaCodec_start(Codec) -> i32 = UNKNOWN;
    AMediaCodec_stop(Codec) -> i32 = UNKNOWN;
    AMediaCodec_flush(Codec) -> i32 = UNKNOWN;
    AMediaCodec_getInputBuffer(Codec, usize, *mut usize) -> *mut u8 = ptr::null_mut();
    AMediaCodec_getOutputBuffer(Codec, usize, *mut usize) -> *mut u8 = ptr::null_mut();
    AMediaCodec_dequeueInputBuffer(Codec, i64) -> isize = -1;
    AMediaCodec_dequeueOutputBuffer(Codec, *mut c_void, i64) -> isize = -1;
    AMediaCodec_queueInputBuffer(Codec, usize, i64, usize, u64, u32) -> i32 = UNKNOWN;
    AMediaCodec_queueSecureInputBuffer(Codec, usize, i64, *mut c_void, u64, u32) -> i32 = UNKNOWN;
    AMediaCodec_getInputFormat(Codec) -> Format = ptr::null_mut();
    AMediaCodec_getOutputFormat(Codec) -> Format = ptr::null_mut();
    AMediaCodec_getBufferFormat(Codec, usize) -> Format = ptr::null_mut();
    AMediaCodec_releaseOutputBuffer(Codec, usize, bool) -> i32 = UNKNOWN;
    AMediaCodec_releaseOutputBufferAtTime(Codec, usize, i64) -> i32 = UNKNOWN;
    AMediaCodec_setOutputSurface(Codec, *mut c_void) -> i32 = UNKNOWN;
    AMediaCodec_setParameters(Codec, Format) -> i32 = UNKNOWN;
    AMediaCodec_signalEndOfInputStream(Codec) -> i32 = UNKNOWN;
}
