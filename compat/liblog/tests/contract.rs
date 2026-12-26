use core::ffi::c_char;
use core::ptr;
use ddb_liblog::{
    __android_log_buf_write as buf_write, __android_log_get_minimum_priority as get_minimum,
    __android_log_is_loggable as is_loggable, __android_log_set_minimum_priority as set_minimum,
    __android_log_write as write,
};

#[test]
fn process_priority_and_discard_sink_contract() {
    // One test owns process-wide settings. Neither address may be dereferenced.
    let opaque = ptr::without_provenance::<c_char>(1);
    let null = ptr::null();
    assert_eq!(get_minimum(), 1);
    let priorities = [i32::MIN, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, i32::MAX];

    for p in priorities {
        for default in priorities {
            let expected = (2..=7).contains(&p) && (2..=8).contains(&default) && p >= default;
            assert_eq!(is_loggable(p, opaque, default), i32::from(expected));
        }
        let expected = if (2..=7).contains(&p) { 1 } else { -1 };
        assert_eq!(write(p, null, opaque), expected);
        assert_eq!(buf_write(0, p, opaque, opaque), expected);
    }

    for buffer in [i32::MIN, -1, 1, 2, 3, 4, 5, 6, 7, 8, i32::MAX] {
        assert_eq!(buf_write(buffer, 7, opaque, opaque), -1);
    }
    assert_eq!(write(7, opaque, null), -1);

    for min in 2..=8 {
        assert_eq!(set_minimum(min), 1);
        assert_eq!(get_minimum(), min);
        for p in priorities {
            let loggable = (2..=7).contains(&p) && p >= min;
            assert_eq!(is_loggable(p, opaque, 8), i32::from(loggable));
            assert_eq!(write(p, opaque, opaque), if loggable { 1 } else { -1 });
        }
        for invalid in [i32::MIN, -1, 0, 9, i32::MAX] {
            assert_eq!(set_minimum(invalid), min);
            assert_eq!(get_minimum(), min);
        }
        assert_eq!(set_minimum(1), min);
    }
    assert_eq!(get_minimum(), 1);
}
