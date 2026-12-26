#![no_std]

// These wrappers are private to the authored fixture. Every non-null handle
// points to a live, exclusive Rust AssetCursor supplied by that fixture.
use core::ffi::c_void;
use ddb_assets::{AssetCursor, Origin};

#[no_mangle]
pub unsafe extern "C" fn AAsset_read(handle: *mut c_void, output: *mut c_void, count: usize) -> i32 {
    let Some(asset) = handle.cast::<AssetCursor<'static>>().as_mut() else { return -1; };
    let count = count.min(asset.remaining()).min(i32::MAX as usize);
    if count == 0 { return 0; }
    if output.is_null() { return -1; }
    // Authored caller supplies at least count writable bytes, disjoint from the asset.
    let destination = core::slice::from_raw_parts_mut(output.cast::<u8>(), count);
    asset.read(destination) as i32
}

#[no_mangle]
pub unsafe extern "C" fn AAsset_seek64(handle: *mut c_void, offset: i64, whence: i32) -> i64 {
    let Some(asset) = handle.cast::<AssetCursor<'static>>().as_mut() else { return -1; };
    let Ok(origin) = Origin::try_from(whence) else { return -1; };
    asset.seek(offset, origin).unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn AAsset_getLength64(handle: *mut c_void) -> i64 {
    handle.cast::<AssetCursor<'static>>().as_ref().map_or(-1, |asset| asset.length() as i64)
}

#[no_mangle]
pub unsafe extern "C" fn AAsset_getRemainingLength64(handle: *mut c_void) -> i64 {
    handle.cast::<AssetCursor<'static>>().as_ref().map_or(-1, |asset| asset.remaining() as i64)
}
