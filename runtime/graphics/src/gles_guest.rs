#![no_std]
#[cfg(installed_combined)]
const OUT_FD: i32 = 7;
#[cfg(installed_combined)]
const IN_FD: i32 = 8;
#[cfg(not(installed_combined))]
const OUT_FD: i32 = 1;
#[cfg(not(installed_combined))]
const IN_FD: i32 = 0;
mod wire;
use core::{
    ptr,
    sync::atomic::{AtomicU32, Ordering},
};
use wire::*;
extern "C" {
    fn read(fd: i32, p: *mut u8, n: usize) -> isize;
    fn write(fd: i32, p: *const u8, n: usize) -> isize;
    fn ddb_current() -> u32;
}
static ERROR: AtomicU32 = AtomicU32::new(0);
fn fail(e: u32) -> u32 {
    let _ = ERROR.compare_exchange(0, e, Ordering::Relaxed, Ordering::Relaxed);
    0
}
#[no_mangle]
pub extern "C" fn glGetError() -> u32 {
    ERROR.swap(0, Ordering::Relaxed)
}
unsafe fn transfer(mut p: *mut u8, mut n: usize, send: bool) -> bool {
    while n != 0 {
        let r = if send { write(OUT_FD, p, n) } else { read(IN_FD, p, n) };
        if r <= 0 {
            return false;
        }
        p = p.add(r as usize);
        n -= r as usize;
    }
    true
}
unsafe fn rpc(op: u32, args: [u32; 4], data: *const u8, n: usize, out: *mut u8, cap: u32) -> u32 {
    let [a, b, c, d] = args;
    let header = [op, a, b, c, d, n as u32];
    let mut reply = [0u32; 3];
    if ddb_current() == 0
        || !transfer(header.as_ptr() as *mut u8, 24, true)
        || !transfer(data as *mut u8, n, true)
        || !transfer(reply.as_mut_ptr().cast(), 12, false)
    {
        return fail(OPERATION);
    }
    let [err, result, len] = reply;
    if len > cap
        || (len != 0 && len == cap)
        || (matches!(op, SHADER_LOG | PROGRAM_LOG) && err == 0 && result != len + 1)
        || !transfer(out, len as usize, false)
    {
        return fail(OPERATION);
    }
    if err != 0 {
        return fail(err);
    }
    result
}
fn call(op: u32, a: u32, b: u32) -> u32 {
    unsafe { rpc(op, [a, b, 0, 0], ptr::null(), 0, ptr::null_mut(), 0) }
}
#[no_mangle]
pub extern "C" fn glCreateShader(t: u32) -> u32 {
    call(CREATE_SHADER, t, 0)
}
#[no_mangle]
pub extern "C" fn glCreateProgram() -> u32 {
    call(CREATE_PROGRAM, 0, 0)
}
#[no_mangle]
pub extern "C" fn glAttachShader(p: u32, s: u32) {
    call(ATTACH, p, s);
}
#[no_mangle]
pub extern "C" fn glBindBuffer(t: u32, b: u32) {
    call(BIND, t, b);
}
#[no_mangle]
pub extern "C" fn glClearColor(r: f32, g: f32, b: f32, a: f32) {
    unsafe {
        rpc(
            COLOR,
            [r.to_bits(), g.to_bits(), b.to_bits(), a.to_bits()],
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
        );
    }
}
macro_rules! single {
    ($f:ident,$op:expr,$v:expr) => {
        #[no_mangle]
        pub extern "C" fn $f(id: u32) {
            call($op, id, $v);
        }
    };
}
single!(glCompileShader, COMPILE, 0);
single!(glDeleteShader, DELETE_SHADER, 0);
single!(glLinkProgram, LINK, 0);
single!(glUseProgram, USE, 0);
single!(glDeleteProgram, DELETE_PROGRAM, 0);
single!(glEnableVertexAttribArray, ENABLE, 1);
single!(glDisableVertexAttribArray, ENABLE, 0);
single!(glClear, CLEAR, 0);
#[no_mangle]
pub unsafe extern "C" fn glShaderSource(
    id: u32,
    count: i32,
    strings: *const *const u8,
    lengths: *const i32,
) {
    if !(0..=16).contains(&count) || (count > 0 && strings.is_null()) {
        fail(VALUE);
        return;
    }
    let mut bytes = [0u8; LIMIT];
    let mut used = 0;
    for i in 0..count as usize {
        let s = *strings.add(i);
        if s.is_null() {
            fail(VALUE);
            return;
        }
        let len = if lengths.is_null() {
            -1
        } else {
            *lengths.add(i)
        };
        let mut n = 0;
        if len < 0 {
            while n <= LIMIT - used && *s.add(n) != 0 {
                n += 1
            }
        } else {
            n = len as usize
        }
        if n > LIMIT - used {
            fail(VALUE);
            return;
        }
        ptr::copy_nonoverlapping(s, bytes.as_mut_ptr().add(used), n);
        used += n;
    }
    rpc(
        SOURCE,
        [id, 0, 0, 0],
        bytes.as_ptr(),
        used,
        ptr::null_mut(),
        0,
    );
}
macro_rules! queries {
    ($iv:ident,$log:ident,$q:expr,$l:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $iv(id: u32, p: u32, out: *mut i32) {
            if out.is_null() {
                fail(VALUE);
                return;
            }
            let v = call($q, id, p);
            if v != 0 {
                *out = (v - 1) as i32
            }
        }
        #[no_mangle]
        pub unsafe extern "C" fn $log(id: u32, size: i32, len: *mut i32, out: *mut u8) {
            if size < 0 || (size > 0 && out.is_null()) {
                fail(VALUE);
                return;
            }
            let cap = (size as u32).min(LIMIT as u32);
            let v = rpc($l, [id, cap, 0, 0], ptr::null(), 0, out, cap);
            if v != 0 {
                if cap > 0 {
                    *out.add((v - 1) as usize) = 0
                }
                if !len.is_null() {
                    *len = (v - 1) as i32
                }
            }
        }
    };
}
queries!(glGetShaderiv, glGetShaderInfoLog, SHADER_IV, SHADER_LOG);
queries!(glGetProgramiv, glGetProgramInfoLog, PROGRAM_IV, PROGRAM_LOG);
#[no_mangle]
pub unsafe extern "C" fn glGenBuffers(n: i32, p: *mut u32) {
    if !(0..=32).contains(&n) || (n > 0 && p.is_null()) {
        fail(VALUE);
        return;
    }
    // Keep the caller's array untouched if the context reaches its object cap.
    let mut ids = [0u32; 32];
    for i in 0..n as usize {
        let id = call(GEN, 0, 0);
        if id == 0 {
            glDeleteBuffers(i as i32, ids.as_ptr());
            return;
        }
        *ids.as_mut_ptr().add(i) = id;
    }
    if n > 0 {
        ptr::copy_nonoverlapping(ids.as_ptr(), p, n as usize);
    }
}
#[no_mangle]
pub unsafe extern "C" fn glDeleteBuffers(n: i32, p: *const u32) {
    if !(0..=32).contains(&n) || (n > 0 && p.is_null()) {
        fail(VALUE);
        return;
    }
    for i in 0..n {
        call(DELETE_BUFFER, *p.add(i as usize), 0);
    }
}
#[no_mangle]
pub unsafe extern "C" fn glBufferData(t: u32, n: isize, p: *const u8, usage: u32) {
    if n as usize > LIMIT {
        fail(VALUE);
        return;
    }
    rpc(
        DATA,
        [t, usage, n as u32, 0],
        p,
        if p.is_null() { 0 } else { n as usize },
        ptr::null_mut(),
        0,
    );
}
#[no_mangle]
pub extern "C" fn glVertexAttribPointer(
    i: u32,
    size: i32,
    t: u32,
    _norm: u8,
    stride: i32,
    offset: usize,
) {
    if t != 0x1406 {
        fail(ENUM);
        return;
    }
    if offset > LIMIT {
        fail(VALUE);
        return;
    }
    // Normalization has no effect for GL_FLOAT.

    unsafe {
        rpc(
            POINTER,
            [i, size as u32, stride as u32, offset as u32],
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
        );
    }
}
#[no_mangle]
pub extern "C" fn glDrawElements(mode: u32, count: i32, t: u32, offset: usize) {
    if offset > LIMIT {
        fail(VALUE);
        return;
    }
    unsafe {
        rpc(
            DRAW,
            [mode, count as u32, t, offset as u32],
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
        );
    }
}

#[no_mangle]
pub extern "C" fn glDrawArrays(mode: u32, first: i32, count: i32) {
    unsafe {
        rpc(
            ARRAYS,
            [mode, first as u32, count as u32, 0],
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
        );
    }
}
