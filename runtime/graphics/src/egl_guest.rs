#![no_std]
const OUT_FD: i32 = 7;
const IN_FD: i32 = 8;

use core::sync::atomic::{AtomicU32, Ordering};
static CURRENT: AtomicU32 = AtomicU32::new(0);
mod installed_window;
#[no_mangle]
pub extern "C" fn ddb_current() -> u32 {
    if !installed_window::scope_active() { return 0; }
    CURRENT.load(Ordering::Relaxed)
}
use core::{ffi::c_void, ptr};

type Token = *mut c_void;
const DISPLAY: Token = 1usize as Token;
const CONFIG: Token = 2usize as Token;

extern "C" {
    fn read(fd: i32, out: *mut u8, count: usize) -> isize;
    fn write(fd: i32, data: *const u8, count: usize) -> isize;
}

#[no_mangle]
pub extern "C" fn ddb_egl_wire(op: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
    if !installed_window::scope_active() { return 0; }
    let words = [op, a, b, c, d, 0];
    let mut reply = [0u8; 4];
    if unsafe { write(OUT_FD, words.as_ptr().cast(), 24) } != 24 {
        return 0;
    }
    let mut used = 0;
    while used < reply.len() {
        let read_count = unsafe { read(IN_FD, reply.as_mut_ptr().add(used), reply.len() - used) };
        if read_count <= 0 {
            return 0;
        }
        used += read_count as usize;
    }
    u32::from_le_bytes(reply)
}

#[no_mangle]
pub extern "C" fn eglGetDisplay(native: Token) -> Token {
    if !installed_window::scope_active() { return ptr::null_mut(); }
    if native.is_null() && ddb_egl_wire(1, 0, 0, 0, 0) == 1 {
        DISPLAY
    } else {
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn eglInitialize(display: Token, major: *mut i32, minor: *mut i32) -> u32 {
    if !installed_window::scope_active() { return 0; }
    if display != DISPLAY || major.is_null() || minor.is_null() {
        return 0;
    }
    if ddb_egl_wire(2, 0, 0, 0, 0) != 0x0105 {
        return 0;
    }
    major.write(1);
    minor.write(5);
    1
}

#[no_mangle]
pub unsafe extern "C" fn eglChooseConfig(
    display: Token,
    attrs: *const i32,
    output: *mut Token,
    count: i32,
    found: *mut i32,
) -> u32 {
    if !installed_window::scope_active() { return 0; }
    if display != DISPLAY || output.is_null() || found.is_null() || count != 1 {
        return 0;
    }
    if !attrs.is_null() && (attrs.read() != 0x3033 || attrs.add(1).read() != 4
        || attrs.add(2).read() != 0x3040 || attrs.add(3).read() != 0x40
        || attrs.add(4).read() != 0x3038) { return 0; }
    if ddb_egl_wire(3, 0, 0, 0, 0) != 1 {
        return 0;
    }
    output.write(CONFIG);
    found.write(1);
    1
}

#[no_mangle]
pub unsafe extern "C" fn eglCreateContext(
    display: Token,
    config: Token,
    share: Token,
    attrs: *const i32,
) -> Token {
    if display != DISPLAY
        || config != CONFIG
        || !share.is_null()
        || attrs.is_null()
        || attrs.read() != 0x3098
        || attrs.add(1).read() != 3
        || attrs.add(2).read() != 0x3038
    {
        return ptr::null_mut();
    }
    installed_window::create_context()
}

#[no_mangle]
pub extern "C" fn eglMakeCurrent(display: Token, draw: Token, read: Token, context: Token) -> u32 {
    let valid = installed_window::current_tokens(draw, read, context);
    if display == DISPLAY && valid {
        let ok = ddb_egl_wire(6, 0, 0, 0, 0);
        CURRENT.store(ok, Ordering::Relaxed);
        ok
    } else {
        0
    }
}
