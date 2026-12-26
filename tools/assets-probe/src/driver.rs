#![no_std]

use core::ffi::c_void;
use ddb_assets::{AccessMode, AssetCatalog, AssetEntry};

extern "C" {
    fn abort() -> !;
    fn AAsset_read(handle: *mut c_void, output: *mut c_void, count: usize) -> i32;
    fn AAsset_seek64(handle: *mut c_void, offset: i64, whence: i32) -> i64;
    fn AAsset_getLength64(handle: *mut c_void) -> i64;
    fn AAsset_getRemainingLength64(handle: *mut c_void) -> i64;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    // Abort only the isolated synthetic fixture on an internal panic.
    unsafe { abort() }
}

// Core's prebuilt unwind metadata refers to this symbol. The fixture is
// compiled with panic=abort and never handles an unwind.
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! {
    unsafe { abort() }
}

const ENTRIES: &[AssetEntry<'static>] = &[
    AssetEntry { name: "fixture/payload.bin", bytes: b"Moon" },
];

#[no_mangle]
pub unsafe extern "C" fn ddb_check_assets() -> i32 {
    let Ok(catalog) = AssetCatalog::new(ENTRIES) else { return 1; };
    let Ok(mut one) = catalog.open("fixture/payload.bin", AccessMode::Streaming) else { return 2; };
    let Ok(mut two) = catalog.open("fixture/payload.bin", AccessMode::Random) else { return 3; };
    if catalog.open("fixture/missing.bin", AccessMode::Unknown).is_ok() { return 4; }
    let a = core::ptr::addr_of_mut!(one).cast();
    let b = core::ptr::addr_of_mut!(two).cast();
    let mut buf = [0u8; 2];
    if AAsset_getLength64(a) != 4 || AAsset_read(a, buf.as_mut_ptr().cast(), 2) != 2 || &buf != b"Mo" {
        return 5;
    }
    if AAsset_getRemainingLength64(a) != 2 || AAsset_getRemainingLength64(b) != 4 {
        return 6;
    }
    if AAsset_seek64(b, -1, 2) != 3 || AAsset_read(b, buf.as_mut_ptr().cast(), 2) != 1 || buf[0] != b'n' {
        return 7;
    }
    if AAsset_read(b, buf.as_mut_ptr().cast(), 2) != 0 || AAsset_getRemainingLength64(b) != 0 {
        return 8;
    }
    if AAsset_seek64(a, 99, 0) != -1 || AAsset_getRemainingLength64(a) != 2 {
        return 9;
    }
    if AAsset_read(a, buf.as_mut_ptr().cast(), 2) != 2 || &buf != b"on" {
        return 10;
    }
    0
}
