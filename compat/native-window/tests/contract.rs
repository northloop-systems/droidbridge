use core::mem::{offset_of, size_of, MaybeUninit};
use core::ptr;
use ddb_native_window::*;

fn expected(width: usize, height: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..height {
        for x in 0..width {
            bytes.extend([(17 * x + 3) as u8, (31 * y + 5) as u8, (x + y + 7) as u8, 255]);
        }
    }
    bytes
}

#[test]
fn lifecycle_padded_stride_and_posted_frame_isolation() {
    assert_eq!(size_of::<ANativeWindowBuffer>(), 48);
    assert_eq!(offset_of!(ANativeWindowBuffer, bits), 16);
    assert_eq!(offset_of!(ANativeWindowBuffer, reserved), 24);
    assert_eq!(size_of::<ARect>(), 16);
    assert!(ddb_window_create(0, 4).is_null());
    assert!(ddb_window_create(4097, 4).is_null());
    let first = ddb_window_create(5, 3);
    assert!(!first.is_null());
    assert!(ddb_window_create(1, 1).is_null());
    assert_eq!(ANativeWindow_getWidth(first), 5);
    assert_eq!(ANativeWindow_getHeight(first), 3);
    assert_eq!(ANativeWindow_getFormat(first), 1);
    // The user resizes the window and puts it back.
    assert_eq!(ddb_window_resize(0, 3), -22);
    assert_eq!(ddb_window_resize(9, 7), 0);
    assert_eq!((ANativeWindow_getWidth(first), ANativeWindow_getHeight(first)), (9, 7));
    assert_eq!(ddb_window_resize(5, 3), 0);
    assert_eq!(ANativeWindow_setBuffersGeometry(first, 0, 1, 1), -22);
    assert_eq!(ANativeWindow_setBuffersGeometry(first, 5, 3, 2), -22);
    assert_eq!(ddb_window_posted_sequence(first), 0);
    let mut out = vec![0x11; 64];
    // SAFETY: all out buffers have live, correctly aligned writable storage;
    // staging access is limited to its successful lock's lifetime.
    unsafe {
        assert_eq!(ddb_window_copy_posted(first, out.as_mut_ptr(), out.len()), -22);
        assert_eq!(ANativeWindow_unlockAndPost(first), -22);
        assert_eq!(ANativeWindow_lock(first, ptr::null_mut(), ptr::null_mut()), -22);
        let mut buf = MaybeUninit::uninit();
        let mut dirty = ARect { left: 1, top: 1, right: 2, bottom: 2 };
        assert_eq!(ANativeWindow_lock(first, buf.as_mut_ptr(), &mut dirty), 0);
        let buf = buf.assume_init();
        assert_eq!((buf.width, buf.height, buf.stride, buf.format), (5, 3, 8, 1));
        assert_eq!(buf.reserved, [0; 6]);
        assert_eq!((dirty.left, dirty.top, dirty.right, dirty.bottom), (0, 0, 5, 3));
        let bytes = core::slice::from_raw_parts_mut(buf.bits.cast::<u8>(), 96);
        assert!(bytes.iter().all(|byte| *byte == 0));
        bytes.fill(0xa5);
        for (visible, row) in expected(5, 3).chunks_exact(20).zip(bytes.chunks_exact_mut(32)) {
            row[..20].copy_from_slice(visible);
        }
        assert_eq!(ANativeWindow_lock(first, MaybeUninit::uninit().as_mut_ptr(), ptr::null_mut()), -16);
        assert_eq!(ANativeWindow_setBuffersGeometry(first, 8, 8, 0), -16);
        ANativeWindow_release(first); // final reference stays live while locked
        assert_eq!(ANativeWindow_getWidth(first), 5);
        assert_eq!(ANativeWindow_unlockAndPost(first), 0);
        assert_eq!(ddb_window_posted_sequence(first), 1);
        assert_eq!(ddb_window_copy_posted(first, out.as_mut_ptr(), 59), -28);
        assert!(out.iter().all(|byte| *byte == 0x11));
        assert_eq!(ddb_window_copy_posted(first, out.as_mut_ptr(), out.len()), 60);
        assert_eq!(&out[..60], expected(5, 3));
        assert_eq!(&out[60..], &[0x11; 4]);
        assert_eq!(ANativeWindow_setBuffersGeometry(first, 2, 2, 0), 0);
        // Geometry changes and active staging do not alter the posted image.
        let mut next = MaybeUninit::uninit();
        assert_eq!(ANativeWindow_lock(first, next.as_mut_ptr(), ptr::null_mut()), 0);
        let next = next.assume_init();
        let staging = core::slice::from_raw_parts_mut(next.bits.cast::<u8>(), 32);
        assert!(staging.iter().all(|byte| *byte == 0));
        staging.fill(0xcc);
        assert_eq!(ddb_window_copy_posted(first, out.as_mut_ptr(), out.len()), 60);
        assert_eq!(&out[..60], expected(5, 3));
        assert_eq!(ANativeWindow_unlockAndPost(first), 0);
        assert_eq!(ddb_window_posted_sequence(first), 2);
        assert_eq!(ddb_window_copy_posted(first, out.as_mut_ptr(), out.len()), 16);
        assert_eq!(&out[..16], &[0xcc; 16]);
        assert_eq!(ANativeWindow_setBuffersGeometry(first, 0, 0, 0), 0);
        assert_eq!(ANativeWindow_getWidth(first), 5);
        ANativeWindow_acquire(first);
        ANativeWindow_release(first);
        assert_eq!(ANativeWindow_getWidth(first), 5);
        ANativeWindow_release(first);
        assert_eq!(ANativeWindow_getWidth(first), -22);
        let second = ddb_window_create(128, 128);
        assert!(!second.is_null() && second != first);
        ANativeWindow_release(first);
        assert_eq!(ANativeWindow_getWidth(second), 128);
        assert_eq!(ddb_window_posted_sequence(second), 0);
        let mut frame = MaybeUninit::uninit();
        assert_eq!(ANativeWindow_lock(second, frame.as_mut_ptr(), ptr::null_mut()), 0);
        let frame = frame.assume_init();
        let bytes = core::slice::from_raw_parts_mut(frame.bits.cast::<u8>(), 65_536);
        assert!(bytes.iter().all(|byte| *byte == 0));
        bytes.fill(0x7a);
        assert_eq!(ANativeWindow_unlockAndPost(second), 0);
        let mut full = vec![0; 65_536];
        assert_eq!(ddb_window_copy_posted(second, full.as_mut_ptr(), full.len()), 65_536);
        assert!(full.iter().all(|byte| *byte == 0x7a));
        ANativeWindow_release(second);
    }
}
