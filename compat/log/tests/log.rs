#![allow(clippy::undocumented_unsafe_blocks, clippy::multiple_unsafe_ops_per_block, clippy::unwrap_used)] // Each only passes C strings, as an app does.
use ddb_log::*;
use std::{ffi::CStr, process::Command, ptr::null};

fn write(priority: i32, message: &CStr) -> i32 { unsafe { __android_log_write(priority, c"tag".as_ptr(), message.as_ptr()) } }
/// Runs a test again in another process, with `DDB_LOG` set, for its log.
fn log(test: &str) -> Vec<String> {
    let output = Command::new(std::env::current_exe().unwrap()).args([test, "--exact"]).env("DDB_LOG", "1").output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    String::from_utf8(output.stderr).unwrap().lines().map(Into::into).collect()
}
fn is_inner() -> bool { std::env::var_os("DDB_LOG").is_some() }

#[test]
fn messages_become_lines() {
    if is_inner() {
        assert_eq!((write(4, c"hello"), write(2, c""), write(7, c"a\nb\x1b[1m\xc3\xa9~ ")), (1, 1, 1));
        let long = std::ffi::CString::new("x".repeat(3000)).unwrap();
        unsafe {
            assert_eq!((__android_log_write(5, null(), c"m".as_ptr()), __android_log_write(5, long.as_ptr(), long.as_ptr())), (1, 1));
            assert_eq!((__android_log_write(5, c"t".as_ptr(), null()), __android_log_buf_write(1, 5, c"t".as_ptr(), c"m".as_ptr()), __android_log_buf_write(0, 5, c"t".as_ptr(), c"m".as_ptr())), (-1, -1, 1));
        }
        assert_eq!([0, 1, 8, -1].map(|priority| write(priority, c"no")), [-1; 4]);
        return;
    }
    let long = format!("[DDB android log 5] {}: {}", "x".repeat(128), "x".repeat(1024));
    assert_eq!(log("messages_become_lines"), ["[DDB android log 4] tag: hello", "[DDB android log 2] tag: ", "[DDB android log 7] tag: a?b?[1m??~ ", "[DDB android log 5] null: m", &long, "[DDB android log 5] t: m"]);
}

#[test]
fn unimportant_ones_are_left_out() {
    if is_inner() {
        let loggable = |priority, default| __android_log_is_loggable(priority, null(), default);
        assert_eq!((loggable(3, 4), loggable(4, 4), loggable(7, 8), loggable(5, 0), loggable(8, 2), loggable(1, 2)), (0, 1, 0, 0, 0, 0));
        assert_eq!((__android_log_get_minimum_priority(), __android_log_set_minimum_priority(5), __android_log_get_minimum_priority()), (1, 1, 5));
        assert_eq!((__android_log_set_minimum_priority(0), __android_log_set_minimum_priority(9)), (5, 5));
        assert_eq!((loggable(4, 2), loggable(5, 8), write(4, c"four"), write(5, c"five")), (0, 1, -1, 1));
        assert_eq!((__android_log_set_minimum_priority(8), write(7, c"seven"), __android_log_set_minimum_priority(1), write(2, c"two")), (5, -1, 8, 1));
        return;
    }
    assert_eq!(log("unimportant_ones_are_left_out"), ["[DDB android log 5] tag: five", "[DDB android log 2] tag: two"]);
}

#[test]
fn an_app_cannot_fill_the_disk() {
    if is_inner() {
        // Each has 1024 bytes with everything around it.
        let message = std::ffi::CString::new("x".repeat(1024 - 26)).unwrap();
        assert!((0..128).all(|_| write(4, &message) == 1));
        assert_eq!(write(4, c""), -1);
        return;
    }
    let lines = log("an_app_cannot_fill_the_disk");
    assert_eq!((lines.len(), lines.iter().map(|line| line.len() + 1).sum::<usize>()), (128, 128 * 1024));
}
