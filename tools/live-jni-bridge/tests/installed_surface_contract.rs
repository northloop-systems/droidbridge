// Independent host contract for scope ownership; actual managed identity and
// Bionic/Mesa rendering are exercised by the separately signed APK launch.
use std::{ffi::c_void, ptr};

type Handle = *mut c_void;
extern "C" {
    fn ddb_surface_scope_begin(env: Handle, surface: Handle, generation: u32, width: i32, height: i32) -> i32;
    fn ddb_surface_scope_end(env: Handle, surface: Handle) -> i32;
    fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle;
    fn ANativeWindow_getWidth(window: Handle) -> i32;
    fn ANativeWindow_getHeight(window: Handle) -> i32;
    fn ANativeWindow_release(window: Handle);
    fn ddb_surface_egl_acquire(window: Handle, out: *mut u32) -> i32;
    fn ddb_surface_egl_release(window: Handle);
    fn ddb_surface_egl_post(window: Handle, pixels: *mut u8, length: usize) -> i32;
    fn ddb_window_posted_sequence(window: Handle) -> u64;
}

#[test]
fn scoped_native_window_retirement_and_exact_posted_stride() {
    let mut env = 0u8;
    let mut first = 0u8;
    let mut next = 0u8;
    let env = (&mut env as *mut u8).cast();
    let first = (&mut first as *mut u8).cast();
    let next = (&mut next as *mut u8).cast();
    unsafe {
        assert_eq!(ddb_surface_scope_begin(env, first, 0, 31, 19), -1);
        assert_eq!(ddb_surface_scope_begin(env, first, 71, 0, 19), -1);
        assert!(ANativeWindow_fromSurface(env, first).is_null());
        assert_eq!(ddb_surface_scope_begin(env, first, 71, 31, 19), 0);
        assert!(ANativeWindow_fromSurface(ptr::null_mut(), first).is_null());
        assert!(ANativeWindow_fromSurface(env, next).is_null());
        let window = ANativeWindow_fromSurface(env, first);
        assert!(!window.is_null());
        assert_eq!(ANativeWindow_getWidth(window), 31);
        assert_eq!(ANativeWindow_getHeight(window), 19);
        let mut geometry = [0u32; 3];
        assert_eq!(ddb_surface_egl_acquire(window, geometry.as_mut_ptr()), 0);
        assert_eq!(geometry, [71, 31, 19]);
        let expected: Vec<u8> = (0..31*19*4).map(|i| (i * 13 % 251) as u8).collect();
        let mut pixels = expected.clone();
        assert_eq!(ddb_surface_egl_post(window, pixels.as_mut_ptr(), pixels.len() - 1), -1);
        assert_eq!(ddb_window_posted_sequence(window), 0);
        assert_eq!(ddb_surface_egl_post(window, pixels.as_mut_ptr(), pixels.len()), 0);
        assert_eq!(pixels, expected);
        assert_eq!(ddb_window_posted_sequence(window), 1);
        // Scope cannot retire or be replaced while either real reference lives.
        assert_eq!(ddb_surface_scope_end(env, first), -1);
        assert_eq!(ddb_surface_scope_begin(env, next, 72, 40, 30), -1);
        ddb_surface_egl_release(window);
        assert_eq!(ddb_surface_scope_end(env, first), -1);
        ANativeWindow_release(window);
        assert_eq!(ddb_surface_scope_end(env, first), 0);
        assert_eq!(ANativeWindow_getWidth(window), -22);
        assert!(ANativeWindow_fromSurface(env, first).is_null());
        assert_eq!(ddb_surface_scope_begin(env, next, 72, 40, 30), 0);
        let resized = ANativeWindow_fromSurface(env, next);
        assert_ne!(window, resized);
        assert_eq!(ANativeWindow_getWidth(resized), 40);
        assert_eq!(ANativeWindow_getHeight(resized), 30);
        assert_eq!(ddb_surface_egl_acquire(window, geometry.as_mut_ptr()), -1);
        ANativeWindow_release(resized);
        assert_eq!(ddb_surface_scope_end(env, next), -2);
        assert_eq!(ANativeWindow_getWidth(resized), -22);
        assert!(ANativeWindow_fromSurface(env, next).is_null());
        // No-post failure still retires the scope; it cannot reuse prior
        // post history, and allocating another scope remains possible.
        assert_eq!(ddb_surface_scope_begin(env, first, 73, 12, 8), 0);
        assert_eq!(ddb_surface_scope_end(env, first), -2);
    }
}
