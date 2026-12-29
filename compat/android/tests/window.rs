//! Who may use the app's window, and when.
#![allow(clippy::unwrap_used)]
use ddb_android::{window::*, Handle};
use std::{mem::offset_of, ptr::{null_mut, without_provenance_mut}, sync::Mutex, thread};

/// There is only one window, so only one test uses it at a time.
static ONE: Mutex<()> = Mutex::new(());
/// Java's references are only compared.
const fn java(number: usize) -> Handle { without_provenance_mut(number * 8) }
const ENV: Handle = java(1);
const FIRST: Handle = java(2);
const NEXT: Handle = java(3);
use ddb_surface_persistent_begin as begin;
use ddb_surface_persistent_end as end;
use ddb_surface_persistent_finish as finish;
fn size(window: Handle) -> (i32, i32) { (ANativeWindow_getWidth(window), ANativeWindow_getHeight(window)) }
const NONE: (i32, i32) = (-22, -22);
fn empty() -> (Buffer, Rect) { (Buffer { width: 0, height: 0, stride: 0, format: 0, bits: null_mut(), reserved: [1; 6] }, Rect { left: 1, top: 1, right: 2, bottom: 2 }) }
fn lock(window: Handle) -> i32 {
    let (mut buffer, mut dirty) = empty();
    // SAFETY: There is room for both.
    unsafe { ANativeWindow_lock(window, &mut buffer, &mut dirty) }
}

#[test]
fn it_lives_as_long_as_the_app_holds_it() {
    let _one = ONE.lock();
    for (env, surface, generation, width, height) in [(null_mut(), FIRST, 71, 31, 19), (ENV, null_mut(), 71, 31, 19), (ENV, FIRST, 0, 31, 19), (ENV, FIRST, 71, 0, 19), (ENV, FIRST, 71, 31, 2049)] {
        assert_eq!(begin(env, surface, generation, width, height), -1);
    }
    assert!(ANativeWindow_fromSurface(ENV, FIRST).is_null());
    assert_eq!((finish(), end(ENV, FIRST), ddb_window_resize(5, 5)), (0, -1, -22));

    assert_eq!((begin(ENV, FIRST, 71, 31, 19), finish()), (0, -1));
    assert_eq!((begin(ENV, NEXT, 72, 40, 30), begin(ENV, FIRST, 71, 31, 19)), (-1, -1), "there is only one");
    assert!(ANativeWindow_fromSurface(null_mut(), FIRST).is_null() && ANativeWindow_fromSurface(ENV, NEXT).is_null());
    let window = ANativeWindow_fromSurface(ENV, FIRST);
    ANativeWindow_acquire(window);
    assert_eq!((size(window), ANativeWindow_getFormat(window)), ((31, 19), 1));

    // The app still holds it, so the next call finds the same one.
    assert_eq!((end(ENV, NEXT), end(ENV, FIRST), end(ENV, FIRST), finish()), (-1, 0, -1, -1));
    assert!(ANativeWindow_fromSurface(ENV, FIRST).is_null());
    // Between the calls it can only read the size.
    ANativeWindow_release(window);
    ANativeWindow_release(window);
    assert_eq!((size(window), ANativeWindow_getFormat(window), ANativeWindow_setBuffersGeometry(window, 8, 8, 1), lock(window), ANativeWindow_unlockAndPost(window)), ((31, 19), -22, -22, -22, -22));
    assert_eq!((begin(ENV, NEXT, 72, 31, 19), begin(ENV, NEXT, 71, 40, 30), begin(ENV, NEXT, 71, 31, 19)), (-1, -1, 0));
    assert_eq!(ANativeWindow_fromSurface(ENV, NEXT), window);
    ANativeWindow_release(window);
    ANativeWindow_release(window);
    assert_eq!(end(ENV, NEXT), 0, "one is left");
    assert_eq!(begin(ENV, FIRST, 71, 31, 19), 0);
    for _ in 0..3 { ANativeWindow_release(window); }
    ANativeWindow_acquire(window);
    ANativeWindow_release(window);
    assert_eq!((end(ENV, FIRST), size(window), finish()), (1, NONE, 0));

    // The next one is another window.
    assert_eq!(begin(ENV, NEXT, 72, 40, 30), 0);
    let other = ANativeWindow_fromSurface(ENV, NEXT);
    ANativeWindow_release(window);
    assert_eq!((other == window, size(other), size(window), size(null_mut())), (false, (40, 30), NONE, NONE));
    ANativeWindow_release(other);
    assert_eq!(end(ENV, NEXT), 1);
}

#[test]
fn other_threads_only_read_the_size() {
    let _one = ONE.lock();
    assert_eq!(begin(ENV, FIRST, 1, 32, 24), 0);
    let window = ANativeWindow_fromSurface(ENV, FIRST);
    let other = |suspended| {
        let [window, env, first] = [window, ENV, FIRST].map(|handle| handle.addr());
        thread::spawn(move || {
            let [window, env, first] = [window, env, first].map(without_provenance_mut);
            ANativeWindow_release(window);
            assert_eq!((size(window), ANativeWindow_getFormat(window), ANativeWindow_setBuffersGeometry(window, 8, 8, 1), lock(window)), ((32, 24), -22, -22, -22));
            assert!(ANativeWindow_fromSurface(env, first).is_null());
            assert_eq!(if suspended { begin(env, first, 1, 32, 24) } else { end(env, first) }, -1);
        }).join().unwrap();
    };
    other(false);
    assert_eq!(end(ENV, FIRST), 0);
    other(true);
    assert_eq!(begin(ENV, FIRST, 1, 32, 24), 0);
    ANativeWindow_release(window);
    assert_eq!(end(ENV, FIRST), 1);
}

#[test]
fn its_size_changes() {
    let _one = ONE.lock();
    assert_eq!(begin(ENV, FIRST, 1, 5, 3), 0);
    let window = ANativeWindow_fromSurface(ENV, FIRST);
    // The user does this, whenever they like.
    for (width, height) in [(0, 3), (3, 0), (4097, 3), (3, -1)] { assert_eq!(ddb_window_resize(width, height), -22); }
    assert_eq!((ddb_window_resize(4096, 7), size(window)), (0, (4096, 7)));
    // The app can ask for another size, and for the window's own again.
    for (width, height, format) in [(0, 1, 1), (1, 0, 1), (4097, 1, 1), (5, 3, 2), (5, 3, -1)] { assert_eq!(ANativeWindow_setBuffersGeometry(window, width, height, format), -22); }
    assert_eq!((ANativeWindow_setBuffersGeometry(window, 2, 2, 0), size(window)), (0, (2, 2)));
    assert_eq!((ANativeWindow_setBuffersGeometry(window, 0, 0, 1), size(window)), (0, (4096, 7)));
    // The next call has the first size again, but the window keeps the new one.
    assert_eq!((end(ENV, FIRST), ddb_window_resize(9, 8), begin(ENV, FIRST, 1, 5, 3), size(window)), (0, 0, 0, (9, 8)));
    ANativeWindow_release(window);
    assert_eq!(end(ENV, FIRST), 1);
}

#[test]
fn an_app_can_draw_into_memory() {
    let _one = ONE.lock();
    assert_eq!((offset_of!(Buffer, bits), offset_of!(Buffer, reserved), size_of::<Buffer>(), size_of::<Rect>()), (16, 24, 48, 16));
    assert_eq!(begin(ENV, FIRST, 1, 5, 3), 0);
    let window = ANativeWindow_fromSurface(ENV, FIRST);
    assert_eq!(ANativeWindow_unlockAndPost(window), -22);
    // SAFETY: The function refuses this.
    assert_eq!(unsafe { ANativeWindow_lock(window, null_mut(), null_mut()) }, -22);
    for (width, height, stride) in [(5, 3, 8), (4, 1, 4), (1921, 1081, 1924)] {
        assert_eq!(ANativeWindow_setBuffersGeometry(window, width, height, 0), 0);
        let (mut buffer, mut dirty) = empty();
        // SAFETY: There is room for both.
        assert_eq!(unsafe { ANativeWindow_lock(window, &mut buffer, &mut dirty) }, 0);
        assert_eq!((&buffer, dirty), (&Buffer { width, height, stride, format: 1, bits: buffer.bits, reserved: [0; 6] }, Rect { left: 0, top: 0, right: width, bottom: height }));
        // SAFETY: The window promised that this is there until it is unlocked.
        let pixels = unsafe { std::slice::from_raw_parts_mut(buffer.bits, (stride * height * 4) as usize) };
        assert!(pixels.iter().all(|byte| *byte == 0));
        pixels.fill(7);
        // Nothing else can happen now.
        ANativeWindow_release(window);
        assert_eq!((lock(window), ANativeWindow_setBuffersGeometry(window, 8, 8, 0), ddb_window_resize(8, 8), end(ENV, FIRST)), (-16, -16, -16, -1));
        ANativeWindow_acquire(window);
        assert_eq!((ANativeWindow_unlockAndPost(window), ANativeWindow_unlockAndPost(window)), (0, -22));
        // SAFETY: There is room for the buffer.
        assert_eq!(unsafe { ANativeWindow_lock(window, &mut empty().0, null_mut()) }, 0);
        assert_eq!(ANativeWindow_unlockAndPost(window), 0);
    }
    ANativeWindow_release(window);
    assert_eq!(end(ENV, FIRST), 1);
}
