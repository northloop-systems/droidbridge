#![no_std]

use core::ffi::c_void;
use core::mem::MaybeUninit;
use core::ptr;

#[repr(C)]
struct Buffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

type Window = *mut c_void;
extern "C" {
    fn ddb_window_create(width: i32, height: i32) -> Window;
    fn ANativeWindow_getWidth(window: Window) -> i32;
    fn ANativeWindow_setBuffersGeometry(window: Window, width: i32, height: i32, format: i32) -> i32;
    fn ANativeWindow_lock(window: Window, buffer: *mut Buffer, dirty: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(window: Window) -> i32;
    fn ANativeWindow_release(window: Window);
    fn ddb_window_copy_posted(window: Window, dest: *mut u8, capacity: usize) -> i32;
    fn ddb_window_posted_sequence(window: Window) -> u64;
}

/// Authored guest writes pixels to the returned buffer. The separate harness
/// passes an exclusive 60-byte output and sends its readback to the host.
#[no_mangle]
pub unsafe extern "C" fn ddb_native_window_driver(output: *mut u8) -> i32 {
    unsafe {
        let window = ddb_window_create(5, 3);
        if window.is_null() || !ddb_window_create(1, 1).is_null() {
            return 10;
        }
        let mut buf = MaybeUninit::uninit();
        if ANativeWindow_unlockAndPost(window) != -22
            || ddb_window_copy_posted(window, output, 60) != -22
            || ANativeWindow_lock(window, buf.as_mut_ptr(), ptr::null_mut()) != 0
        {
            return 11;
        }
        let frame = buf.assume_init();
        if frame.width != 5 || frame.height != 3 || frame.stride != 8
            || frame.format != 1 || frame.bits.is_null() {
            return 12;
        }
        let bits = frame.bits.cast::<u8>();
        for y in 0..3usize {
            for x in 0..32usize {
                if bits.add(y * 32 + x).read() != 0 {
                    return 13;
                }
                bits.add(y * 32 + x).write(0xa5);
            }
            for x in 0..5usize {
                let p = bits.add(y * 32 + x * 4);
                p.write((17*x + 3) as u8);
                p.add(1).write((31*y + 5) as u8);
                p.add(2).write((x+y+7) as u8);
                p.add(3).write(255);
            }
        }
        if ANativeWindow_setBuffersGeometry(window, 2, 2, 1) != -16
            || ANativeWindow_unlockAndPost(window) != 0
            || ddb_window_posted_sequence(window) != 1
            || ddb_window_copy_posted(window, output, 59) != -28
            || ddb_window_copy_posted(window, output, 60) != 60 {
            return 14;
        }
        ANativeWindow_release(window);
        let next = ddb_window_create(5, 3);
        if next.is_null() || next == window || ANativeWindow_getWidth(window) != -22
            || ddb_window_posted_sequence(next) != 0 {
            return 15;
        }
        ANativeWindow_release(next);
    }
    0
}
