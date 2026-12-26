#![no_std]

use core::sync::atomic::{AtomicU32, Ordering};

extern "C" {
    fn ddb_egl_wire(op: u32, a: u32, b: u32, c: u32, d: u32) -> u32;
}

static ERROR: AtomicU32 = AtomicU32::new(0);

fn cmd(op: u32, a: u32, b: u32, c: u32, d: u32) {
    if unsafe { ddb_egl_wire(op, a, b, c, d) } != 1 {
        ERROR.store(0x0502, Ordering::Relaxed);
    }
}

#[no_mangle]
pub extern "C" fn glClearColor(r: f32, g: f32, b: f32, a: f32) {
    cmd(7, r.to_bits(), g.to_bits(), b.to_bits(), a.to_bits());
}

#[no_mangle]
pub extern "C" fn glClear(mask: u32) { cmd(8, mask, 0, 0, 0); }

#[no_mangle]
pub extern "C" fn glDrawArrays(mode: u32, first: i32, count: i32) {
    cmd(9, mode, first as u32, count as u32, 0);
}

#[no_mangle]
pub extern "C" fn glGetError() -> u32 { ERROR.swap(0, Ordering::Relaxed) }
