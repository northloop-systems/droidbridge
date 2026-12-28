use core::{mem::MaybeUninit, ptr};
use ddb_native_window::*;

#[test]
fn suspension_and_owner_gate_the_retained_opaque_window() {
    let window = ddb_window_create(32, 24);
    assert!(!window.is_null());
    assert_eq!(ddb_window_bind_owner(window), 0);
    ANativeWindow_acquire(window);
    let token = window.addr(); // Deliberately opaque integer handle, never dereferenced.
    std::thread::spawn(move || {
        let old = ptr::without_provenance_mut(token);
        assert_eq!(ANativeWindow_getWidth(old), 32); // Size is readable anywhere.
        assert_eq!(ANativeWindow_getFormat(old), -22); // Everything else is not.
        assert_eq!(ANativeWindow_setBuffersGeometry(old, 8, 8, 1), -22);
        assert_ne!(ddb_window_suspend(old), 0);
        ANativeWindow_release(old);
    }).join().unwrap();
    assert_eq!(ANativeWindow_getWidth(window), 32);
    assert_ne!(ddb_window_release_owner(window), 0);
    let mut buffer = MaybeUninit::uninit();
    unsafe {
        assert_eq!(ANativeWindow_lock(window, buffer.as_mut_ptr(), ptr::null_mut()), 0);
        assert_ne!(ddb_window_suspend(window), 0);
        assert_eq!(ANativeWindow_unlockAndPost(window), 0);
    }
    assert_eq!(ddb_window_suspend(window), 0);
    assert_eq!(ddb_window_scope_active(window), 0);
    assert_eq!(ANativeWindow_getWidth(window), 32);
    assert_eq!(ANativeWindow_getHeight(window), 24);
    assert_eq!(ANativeWindow_getFormat(window), -22);
    assert_eq!(ANativeWindow_setBuffersGeometry(window, 8, 8, 1), -22);
    unsafe { assert_eq!(ANativeWindow_lock(window, buffer.as_mut_ptr(), ptr::null_mut()), -22); }
    ANativeWindow_release(window); // Cannot alter suspended lease refs.
    std::thread::spawn(move || {
        assert_ne!(ddb_window_resume(ptr::without_provenance_mut(token)), 0);
    }).join().unwrap();
    assert_eq!(ddb_window_resume(window), 0);
    assert_eq!(ANativeWindow_getHeight(window), 24);
    assert_ne!(ddb_window_release_owner(window), 0);
    ANativeWindow_release(window);
    assert_eq!(ddb_window_release_owner(window), 0);
    assert_eq!(ANativeWindow_getWidth(window), -22);
    let second = ddb_window_create(40, 30);
    assert_ne!(second, window);
    assert_eq!(ANativeWindow_getWidth(window), -22);
    assert_eq!(ddb_window_release_owner(second), 0);
}
