#![no_std]

use core::ffi::{c_char, c_void};
use core::mem::MaybeUninit;
use core::ptr;

#[cfg(not(authored_sized))]
const WIDTH: i32 = 32;
#[cfg(not(authored_sized))]
const HEIGHT: i32 = 24;
#[cfg(authored_sized)]
const WIDTH: i32 = 40;
#[cfg(authored_sized)]
const HEIGHT: i32 = 30;
const BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;

type Handle = *mut c_void;

#[repr(C)]
struct Buffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

extern "C" {
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
    fn AConfiguration_new() -> Handle;
    fn AConfiguration_delete(config: Handle);
    fn AConfiguration_setOrientation(config: Handle, value: i32);
    fn AConfiguration_setDensity(config: Handle, value: i32);
    fn AConfiguration_setSdkVersion(config: Handle, value: i32);
    fn AConfiguration_getOrientation(config: Handle) -> i32;
    fn AConfiguration_getDensity(config: Handle) -> i32;
    fn AConfiguration_getSdkVersion(config: Handle) -> i32;
    fn ddb_window_create(width: i32, height: i32) -> Handle;
    fn ddb_window_copy_posted(window: Handle, out: *mut u8, capacity: usize) -> i32;
    fn ddb_window_posted_sequence(window: Handle) -> u64;
    fn ANativeWindow_getWidth(window: Handle) -> i32;
    fn ANativeWindow_getHeight(window: Handle) -> i32;
    fn ANativeWindow_lock(window: Handle, out: *mut Buffer, dirty: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(window: Handle) -> i32;
    fn ANativeWindow_release(window: Handle);
}

/// Only invoked by the authored ARM64 fixture with distinct, valid exact-frame-size
/// input and output ranges. Returns an error before any output on failure.
#[no_mangle]
pub unsafe extern "C" fn ddb_guest_render(input: *const u8, output: *mut u8, length: usize) -> i32 {
    if input.is_null() || output.is_null() || length != BYTES {
        return 10;
    }
    unsafe {
        if __android_log_write(4, c"ddb-native-services".as_ptr(), c"authored frame".as_ptr()) != 1 {
            return 11;
        }
        let config = AConfiguration_new();
        if config.is_null() {
            return 12;
        }
        AConfiguration_setOrientation(config, 2);
        AConfiguration_setDensity(config, 160);
        AConfiguration_setSdkVersion(config, 35);
        let values = (
            AConfiguration_getOrientation(config),
            AConfiguration_getDensity(config),
            AConfiguration_getSdkVersion(config),
        );
        AConfiguration_delete(config);
        if values != (2, 160, 35) {
            return 13;
        }
        // Read and validate the qualifier-controlled buffer orientation.
        let (width, height) = if values.0 == 2 { (WIDTH, HEIGHT) } else { (HEIGHT, WIDTH) };
        let window = ddb_window_create(width, height);
        if window.is_null() || ANativeWindow_getWidth(window) != WIDTH
            || ANativeWindow_getHeight(window) != HEIGHT {
            return 14;
        }
        let mut buffer = MaybeUninit::uninit();
        if ANativeWindow_lock(window, buffer.as_mut_ptr(), ptr::null_mut()) != 0 {
            return 15;
        }
        let frame = buffer.assume_init();
        if (frame.width, frame.height, frame.format) != (WIDTH, HEIGHT, 1)
            || frame.stride < WIDTH || frame.stride > 128 || frame.bits.is_null() {
            return 16;
        }
        let visible = WIDTH as usize * 4;
        let pitch = frame.stride as usize * 4;
        // Write every pixel through the lock's actual guest-owned memory.
        for row in 0..HEIGHT as usize {
            for i in 0..visible {
                frame.bits.cast::<u8>().add(row * pitch + i).write_volatile(
                    input.add(row * visible + i).read_volatile()
                );
            }
        }
        if ANativeWindow_unlockAndPost(window) != 0
            || ddb_window_posted_sequence(window) != 1
            || ddb_window_copy_posted(window, output, BYTES) != BYTES as i32 {
            return 17;
        }
        ANativeWindow_release(window);
        if ANativeWindow_getWidth(window) != -22 {
            return 18;
        }
    }
    0
}
