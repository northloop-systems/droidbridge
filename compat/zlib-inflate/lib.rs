//! Bounded Bionic z_stream inflation ABI. The rest of zlib is intentionally
//! not exported; callers must obey the native C pointer/buffer contract.
#![no_std]
use core::{ffi::{c_char,c_void}, mem::{size_of,MaybeUninit}, ptr, cell::UnsafeCell, sync::atomic::{AtomicBool, Ordering}};
use zlib_rs::{c_api::z_stream, inflate as engine, InflateFlush, ReturnCode};

const _: () = {
    assert!(size_of::<z_stream>() == 112);
    assert!(core::mem::offset_of!(z_stream, state) == 56);
    assert!(core::mem::offset_of!(z_stream, zalloc) == 64);
    assert!(core::mem::offset_of!(z_stream, zfree) == 72);
    assert!(core::mem::offset_of!(z_stream, opaque) == 80);
    assert!(core::mem::offset_of!(z_stream, data_type) == 88);
    assert!(core::mem::offset_of!(z_stream, adler) == 96);
    assert!(core::mem::offset_of!(z_stream, reserved) == 104);
};
const MAX_STREAMS: usize = 16;
const MAX_ALLOCATION: usize = 256 * 1024;
const MAX_CHUNK: u32 = 16 * 1024 * 1024;
// Serialize the small registry and real inflater operations, so copied
// or stale stream records cannot double-free state and inflate the budget.
struct Registry(UnsafeCell<[(usize, usize); MAX_STREAMS]>);
unsafe impl Sync for Registry {}
static STREAMS: Registry = Registry(UnsafeCell::new([(0, 0); MAX_STREAMS]));
static LOCK: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Guard {
    fn acquire() -> Self {
        while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        Self
    }
    fn slots(&mut self) -> &mut [(usize, usize); MAX_STREAMS] {
        unsafe { &mut *STREAMS.0.get() }
    }
}
impl Drop for Guard {
    fn drop(&mut self) { LOCK.store(false, Ordering::Release); }
}
extern "C" { fn calloc(n: usize, size: usize) -> *mut c_void; fn free(p: *mut c_void); }

unsafe extern "C" fn allocate(_: *mut c_void, n: u32, size: u32) -> *mut c_void {
    let Some(bytes) = (n as usize).checked_mul(size as usize) else { return ptr::null_mut(); };
    if bytes == 0 || bytes > MAX_ALLOCATION { return ptr::null_mut(); }
    unsafe { calloc(n as usize, size as usize) }
}
unsafe extern "C" fn release(_: *mut c_void, p: *mut c_void) { unsafe { free(p) } }

#[no_mangle]
pub extern "C" fn zlibVersion() -> *const c_char { c"1.3.1-ddb-inflate".as_ptr() }

#[no_mangle]
pub unsafe extern "C" fn inflateInit_(stream: *mut z_stream, version: *const c_char, length: i32) -> i32 {
    unsafe { inflateInit2_(stream, 15, version, length) }
}

#[no_mangle]
pub unsafe extern "C" fn inflateInit2_(stream: *mut z_stream, bits: i32, version: *const c_char, length: i32) -> i32 {
    if version.is_null() || unsafe{*version} != b'1' as c_char || length != size_of::<z_stream>() as i32 { return ReturnCode::VersionError as i32; }
    let mut guard = Guard::acquire();
    let addr = stream as usize;
    if stream.is_null() || guard.slots().iter().any(|&(owner,_)| owner == addr) { return -2; }
    // zlib initialization requires only the input and allocator fields to
    // be initialized by the caller. Do not form a Rust reference to the
    // partly initialized C stream; initialize all fields before doing so.
    let zalloc = unsafe { ptr::addr_of!((*stream).zalloc).read() };
    let zfree = unsafe { ptr::addr_of!((*stream).zfree).read() };
    if !matches!(bits, -15..=-8 | 8..=15) || zalloc.is_some() || zfree.is_some() {
        return ReturnCode::StreamError as i32;
    }
    let Some(slot) = guard.slots().iter_mut().find(|slot| slot.0 == 0) else {
        return ReturnCode::MemError as i32;
    };
    let next_in = unsafe { ptr::addr_of!((*stream).next_in).read() };
    let avail_in = unsafe { ptr::addr_of!((*stream).avail_in).read() };
    let mut initialized = z_stream::default();
    initialized.next_in = next_in;
    initialized.avail_in = avail_in;
    initialized.zalloc = Some(allocate);
    initialized.zfree = Some(release);
    unsafe { stream.write(initialized); }
    let stream = unsafe { &mut *stream };
    let result = engine::init(stream, zlib_rs::InflateConfig { window_bits: bits });
    if result != ReturnCode::Ok {
        stream.zalloc = None;
        stream.zfree = None;
    } else {
        *slot = (addr, stream.state as usize);
    }
    result as i32
}

unsafe fn live<'a>(stream: *mut z_stream, guard: &'a mut Guard) -> Option<&'a mut engine::InflateStream<'a>> {
    if stream.is_null() || !guard.slots().iter().any(|slot| slot.0 == stream as usize) {return None;}
    let s = unsafe { stream.as_ref()? };
    if s.state.is_null() || !guard.slots().contains(&(stream as usize, s.state as usize)) { return None; }
    if s.zalloc.map(|f|f as usize) != Some(allocate as usize) || s.zfree.map(|f|f as usize) != Some(release as usize) || !s.opaque.is_null() { return None; }
    unsafe { engine::InflateStream::from_stream_mut(stream) }
}

#[no_mangle]
pub unsafe extern "C" fn inflate(stream: *mut z_stream, flush: i32) -> i32 {
    let mut guard = Guard::acquire();
    if stream.is_null() || !guard.slots().iter().any(|slot| slot.0 == stream as usize) {return -2;}
    let Some(s) = (unsafe { stream.as_ref() }) else { return -2; };
    if s.avail_in > MAX_CHUNK || s.avail_out > MAX_CHUNK || s.next_out.is_null() || (s.avail_in != 0 && s.next_in.is_null()) {
        return -2;
    }
    let Ok(flush) = InflateFlush::try_from(flush) else { return -2; };
    let Some(s) = (unsafe { live(stream, &mut guard) }) else { return -2; };
    unsafe { engine::inflate(s, flush) as i32 }
}
#[no_mangle]
pub unsafe extern "C" fn inflateReset(stream: *mut z_stream) -> i32 {
    let mut guard = Guard::acquire();
    let Some(s) = (unsafe { live(stream, &mut guard) }) else { return -2; };
    engine::reset(s) as i32
}
#[no_mangle]
pub unsafe extern "C" fn inflateEnd(stream: *mut z_stream) -> i32 {
    let mut guard = Guard::acquire();
    if unsafe { live(stream, &mut guard) }.is_none() { return -2; }
    let result = engine::end(unsafe { &mut *stream.cast::<MaybeUninit<z_stream>>() });
    if result == ReturnCode::Ok {
        if let Some(slot) = guard.slots().iter_mut().find(|slot| slot.0 == stream as usize) { *slot=(0,0); }
        unsafe { (*stream).zalloc = None; (*stream).zfree = None; }
    }
    result as i32
}
#[cfg(target_os = "android")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    extern "C" { fn abort() -> !; }
    unsafe { abort() }
}
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! {
    extern "C" { fn abort() -> !; }
    unsafe { abort() }
}
