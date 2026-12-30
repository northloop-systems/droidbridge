//! The app's libraries.
use super::{complain, give_up, patch, threads};
use crate::link::{Channel, Side, PAYLOAD};
use core::{ffi::{c_char, c_void, CStr}, mem::transmute, ptr::NonNull};
use ddb_system::{ignore_broken_pipes, text, Library, Mutex};

extern "C" { fn dlerror() -> *const c_char; }

/// Those that Java loaded, in this order.
static LOADED: Mutex<([Option<Library>; 128], usize)> = Mutex::new(([None; 128], 0));

/// Before any library of the app is there.
pub fn prepare() -> bool {
    ignore_broken_pipes();
    // The same library that the app uses, if it does.
    // SAFETY: It is a part of the runtime.
    let Some(android) = (unsafe { Library::open(c"/fixture/libandroid.so") }) else { return true; };
    let opened = |name: &CStr| android.symbol(name).is_some_and(|open| {
        // SAFETY: Both functions are like this.
        let open = unsafe { transmute::<NonNull<c_void>, extern "C" fn() -> i32>(open) };
        let failed = open();
        if failed != 0 { complain(format_args!("DDB {name:?} failed")); }
        failed == 0
    });
    opened(c"ddb_window_open_to_all") && opened(c"ddb_assets_open_to_all")
}

/// Load the library whose path came along, and let it get ready. The answer is 0 and the version
/// of JNI that it wants, or 1 and why it could not be loaded.
pub fn load(channel: &Channel) {
    let Ok(path) = CStr::from_bytes_until_nul(channel.payload()) else { give_up(format_args!("DDB a library has no name")); };
    // SAFETY: It belongs to the app, which is what this program runs.
    let Some(library) = (unsafe { Library::open(path) }) else {
        // SAFETY: This always works, and the text stays until the next error in this thread.
        let why = unsafe { text(dlerror(), PAYLOAD) }.map_or(&b"unknown error"[..], |(why, _)| why);
        return channel.answer(Side::Guest, [1, 0], &[why]);
    };
    {
        let mut loaded = LOADED.lock();
        let (all, count) = &mut *loaded;
        let Some(place) = all.get_mut(*count) else { return channel.answer(Side::Guest, [1, 0], &[b"too many libraries"]); };
        *place = Some(library);
        *count += 1;
    }
    if path == patch::PATH {
        return if patch::start(library) { channel.answer(Side::Guest, [0, 0], &[]) } else { channel.answer(Side::Guest, [1, 0], &[b"it does not want to"]) };
    }
    // From here on the payload is no longer the path, as this may call Java.
    let version = library.symbol(c"JNI_OnLoad").map_or(0, |start| {
        // SAFETY: JNI says that a function with this name is one like this.
        let start = unsafe { transmute::<NonNull<c_void>, extern "C" fn(*const c_void, *const c_void) -> i32>(start) };
        start(threads::vm(), core::ptr::null())
    });
    channel.answer(Side::Guest, [0, version as u32 as u64], &[]);
}

/// The address of the first of these names, each with a zero after it, that a library has, or 0.
pub fn find(channel: &Channel) {
    let mut found = 0;
    let loaded = LOADED.lock();
    let mut rest = channel.payload();
    while let (0, Ok(name)) = (found, CStr::from_bytes_until_nul(rest)) {
        rest = &rest[name.count_bytes() + 1..];
        found = loaded.0.iter().flatten().find_map(|library| library.symbol(name)).map_or(0, |symbol| symbol.addr().get() as u64);
    }
    drop(loaded);
    channel.answer(Side::Guest, [found, 0], &[]);
}
