//! Who may use the app's window, and when.
use ddb_installed_surface::*;
use ddb_native_window::{ANativeWindow_getHeight, ANativeWindow_getWidth, ANativeWindow_release, ddb_window_posted_sequence};
use std::ptr::{null_mut, without_provenance_mut};

#[test]
fn a_window_lives_as_long_as_the_app_holds_it() {
    // Only compared, never read.
    let [env, first, next] = [8, 16, 24].map(without_provenance_mut);
    let begin = ddb_surface_persistent_begin;
    let end = ddb_surface_persistent_end;
    for (env, surface, generation, width, height) in [(null_mut(), first, 71, 31, 19), (env, null_mut(), 71, 31, 19), (env, first, 0, 31, 19), (env, first, 71, 0, 19), (env, first, 71, 31, 2049)] {
        assert_eq!(begin(env, surface, generation, width, height), -1);
    }
    assert!(ANativeWindow_fromSurface(env, first).is_null());
    assert_eq!((ddb_surface_scope_active(), ddb_surface_persistent_finish(), end(env, first)), (0, 0, -1));

    assert_eq!(begin(env, first, 71, 31, 19), 0);
    assert_eq!((ddb_surface_scope_active(), ddb_surface_persistent_finish()), (1, -1));
    assert_eq!(begin(env, next, 72, 40, 30), -1, "there is only one");
    assert!(ANativeWindow_fromSurface(null_mut(), first).is_null() && ANativeWindow_fromSurface(env, next).is_null());
    let window = ANativeWindow_fromSurface(env, first);
    assert_eq!((ANativeWindow_getWidth(window.cast()), ANativeWindow_getHeight(window.cast())), (31, 19));
    let mut geometry = [0; 3];
    // SAFETY: There is room for three numbers.
    assert_eq!(unsafe { ddb_surface_egl_acquire(window, geometry.as_mut_ptr()) }, 0);
    assert_eq!(geometry, [71, 31, 19]);

    let expected: Vec<u8> = (0..31 * 19 * 4).map(|i| (i * 13 % 251) as u8).collect();
    let mut pixels = expected.clone();
    // SAFETY: The size is that of the pixels, or less.
    assert_eq!(unsafe { ddb_surface_egl_post(window, pixels.as_mut_ptr(), pixels.len() - 1) }, -1);
    assert_eq!(ddb_window_posted_sequence(window.cast()), 0);
    // SAFETY: As above.
    assert_eq!(unsafe { ddb_surface_egl_post(window, pixels.as_mut_ptr(), pixels.len()) }, 0);
    assert_eq!((pixels, ddb_window_posted_sequence(window.cast())), (expected, 1));

    // The app still holds it, so the next call finds the same one.
    assert_eq!(end(env, next), -1);
    assert_eq!(end(env, first), 0);
    assert_eq!((ddb_surface_scope_active(), ddb_surface_persistent_finish(), end(env, first)), (0, -1, -1));
    assert!(ANativeWindow_fromSurface(env, first).is_null());
    assert_eq!(begin(env, next, 72, 31, 19), -1);
    assert_eq!(begin(env, next, 71, 40, 30), -1);
    assert_eq!(begin(env, next, 71, 31, 19), 0);
    // SAFETY: It gave this window.
    unsafe { ddb_surface_egl_release(window) };
    assert_eq!(end(env, next), 0, "one reference is left");
    assert_eq!(begin(env, first, 71, 31, 19), 0);
    ANativeWindow_release(window.cast());
    assert_eq!(end(env, first), 1);
    assert!(ANativeWindow_getWidth(window.cast()) < 0);
    assert_eq!(ddb_surface_persistent_finish(), 0);

    // The next one is another window.
    assert_eq!(begin(env, next, 72, 40, 30), 0);
    let resized = ANativeWindow_fromSurface(env, next);
    assert_ne!(window, resized);
    assert_eq!((ANativeWindow_getWidth(resized.cast()), ANativeWindow_getHeight(resized.cast())), (40, 30));
    // SAFETY: As above.
    assert_eq!(unsafe { ddb_surface_egl_acquire(window, geometry.as_mut_ptr()) }, -1);
    ANativeWindow_release(resized.cast());
    assert_eq!(end(env, next), 1);
}
