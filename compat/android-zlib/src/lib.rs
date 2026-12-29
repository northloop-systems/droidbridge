#![no_std]

// Keep the guest's zlib ABI in a separate DSO with only its own exports. Those for gzip files (gz...) are missing.
extern crate libz_rs_sys;

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;

struct Bionic;

extern "C" {
    fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> i32;
    fn free(ptr: *mut c_void);
    fn abort() -> !;
}

#[global_allocator]
static ALLOCATOR: Bionic = Bionic;

// Bionic accepts power-of-two alignments at least as wide as a pointer.
unsafe impl GlobalAlloc for Bionic {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut ptr = core::ptr::null_mut();
        let align = layout.align().max(core::mem::size_of::<usize>());
        if posix_memalign(&mut ptr, align, layout.size()) != 0 {
            return core::ptr::null_mut();
        }
        ptr.cast()
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        free(ptr.cast());
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { abort() }
}

// The pinned alloc rlib references this symbol even in panic-abort builds.
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! {
    unsafe { abort() }
}
