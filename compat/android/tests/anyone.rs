//! The window in a runtime where any thread may use it at any time.
use ddb_android::{window::*, Handle};
use std::{ffi::{c_char, CStr}, ptr::{from_ref, null, null_mut, without_provenance_mut}, sync::atomic::{AtomicI64, AtomicU32, Ordering::SeqCst}, thread};

const SURFACE: Handle = without_provenance_mut(8);
const OTHER: Handle = without_provenance_mut(16);
static GEOMETRY: AtomicI64 = AtomicI64::new(0);
static CLEARED: AtomicU32 = AtomicU32::new(0);

extern "C" fn class(_: Handle, object: Handle) -> Handle { object }
/// # Safety
/// Both are texts.
unsafe extern "C" fn method(_: Handle, class: Handle, name: *const c_char, signature: *const c_char) -> Handle {
    // SAFETY: The caller promises this.
    let (name, signature) = (unsafe { CStr::from_ptr(name) }, unsafe { CStr::from_ptr(signature) });
    assert_eq!((name, signature), (c"ddbGeometrySnapshot", c"()J"));
    if class == SURFACE { class } else { null_mut() }
}
extern "C" fn call(_: Handle, object: Handle, method: Handle, _: *const u64) -> i64 { assert_eq!((object, method), (SURFACE, SURFACE)); GEOMETRY.load(SeqCst) }
extern "C" fn clear(_: Handle) { CLEARED.fetch_add(1, SeqCst); }
extern "C" fn delete(_: Handle, _: Handle) { }

#[test]
fn any_thread_can_use_it() {
    let mut functions = [null::<()>(); 233];
    functions[17] = clear as *const ();
    functions[23] = delete as *const ();
    functions[31] = class as *const ();
    functions[33] = method as *const ();
    functions[54] = call as *const ();
    let table = functions.as_ptr();
    let env: Handle = from_ref(&table).cast_mut().cast();
    let set = |generation: i64, width: i64, height: i64| GEOMETRY.store(generation << 32 | width << 16 | height, SeqCst);

    assert_eq!(ddb_window_open_to_all(), 0);
    assert!(ANativeWindow_fromSurface(env, null_mut()).is_null() && ANativeWindow_fromSurface(null_mut(), SURFACE).is_null());
    assert!(ANativeWindow_fromSurface(env, OTHER).is_null(), "that is no Surface");
    assert_eq!(CLEARED.load(SeqCst), 1);
    assert!(ANativeWindow_fromSurface(env, SURFACE).is_null(), "it is gone");

    set(1, 640, 480);
    let window = ANativeWindow_fromSurface(env, SURFACE);
    assert_eq!((ANativeWindow_getWidth(window), ANativeWindow_getHeight(window)), (640, 480));
    let number = window.addr();
    thread::spawn(move || {
        let window = without_provenance_mut(number);
        assert_eq!((ANativeWindow_getFormat(window), ANativeWindow_setBuffersGeometry(window, 320, 240, 0), ANativeWindow_getWidth(window)), (1, 0, 320));
        ANativeWindow_release(window);
    }).join().expect("the other thread");
    // The same Surface keeps the size that the app chose. A new one does not.
    assert_eq!((ANativeWindow_fromSurface(env, SURFACE), ANativeWindow_getWidth(window)), (window, 320));
    set(2, 800, 600);
    assert_eq!((ANativeWindow_fromSurface(env, SURFACE), ANativeWindow_getWidth(window)), (window, 800));
}
