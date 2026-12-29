//! PulseAudio's simple interface, which PipeWire has too. It is loaded when it is
//! needed, so that a computer without it only has no sound. This is the only part
//! of the program with unsafe code: a C library cannot be called without.
#![allow(unsafe_code)]
use std::{ffi::{c_char, c_int, c_void, CStr, CString}, ptr::{self, NonNull}};

/// `pa_sample_spec` and `pa_buffer_attr`.
#[repr(C)]
struct Format { format: c_int, rate: u32, channels: u8 }
#[repr(C)]
struct Buffering { maximum: u32, target: u32, prebuffer: u32, request: u32, fragment: u32 }
type New = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Format, *const c_void, *const Buffering, *mut c_int) -> *mut c_void;
type Write = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);

#[derive(Clone, Copy)]
pub struct Library { new: New, write: Write, free: Free }
/// An open stream of 16-bit little-endian samples.
pub struct Stream { library: Library, stream: NonNull<c_void> }

impl Library {
    pub fn load() -> Option<Self> {
        // SAFETY: loading it has no other requirements. It is never unloaded.
        let library = NonNull::new(unsafe { libc::dlopen(c"libpulse-simple.so.0".as_ptr(), libc::RTLD_NOW) })?;
        // SAFETY: the library stays loaded.
        let find = |name: &CStr| NonNull::new(unsafe { libc::dlsym(library.as_ptr(), name.as_ptr()) }).map(NonNull::as_ptr);
        // SAFETY: this is the type that pulse/simple.h gives the function.
        let new = unsafe { std::mem::transmute::<*mut c_void, New>(find(c"pa_simple_new")?) };
        // SAFETY: as above.
        let write = unsafe { std::mem::transmute::<*mut c_void, Write>(find(c"pa_simple_write")?) };
        // SAFETY: as above.
        let free = unsafe { std::mem::transmute::<*mut c_void, Free>(find(c"pa_simple_free")?) };
        Some(Self { new, write, free })
    }

    /// Open a device, or the default one. An error is PulseAudio's number for it.
    pub fn open(self, title: &str, device: Option<&str>, rate: u32, channels: u8) -> Result<Stream, i32> {
        const PLAYBACK: c_int = 1;
        const S16LE: c_int = 3;
        const INVALID: i32 = 3;
        const DEFAULT: u32 = u32::MAX;
        let title = CString::new(title).unwrap_or_default();
        let device = device.map(CString::new).transpose().map_err(|_| INVALID)?;
        let format = Format { format: S16LE, rate, channels };
        // A twentieth of a second, to keep the delay short.
        let buffering = Buffering { maximum: DEFAULT, target: rate / 20 * u32::from(channels) * 2, prebuffer: DEFAULT, request: DEFAULT, fragment: DEFAULT };
        let mut error = 0;
        // SAFETY: the texts and structures live until it returns, and it keeps none of them.
        let stream = unsafe { (self.new)(ptr::null(), title.as_ptr(), PLAYBACK, device.as_ref().map_or(ptr::null(), |d| d.as_ptr()), c"Game".as_ptr(), &format, ptr::null(), &buffering, &mut error) };
        NonNull::new(stream).map(|stream| Stream { library: self, stream }).ok_or(error)
    }
}
impl Stream {
    /// Returns false if the stream has ended.
    pub fn play(&mut self, samples: &[u8]) -> bool {
        // SAFETY: the stream is open, and the length is that of the samples.
        unsafe { (self.library.write)(self.stream.as_ptr(), samples.as_ptr().cast(), samples.len(), ptr::null_mut()) >= 0 }
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: the stream is open, and nothing uses it after this.
        unsafe { (self.library.free)(self.stream.as_ptr()) }
    }
}
