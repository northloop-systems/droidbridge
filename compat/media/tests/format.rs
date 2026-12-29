#![allow(clippy::undocumented_unsafe_blocks, clippy::multiple_unsafe_ops_per_block, clippy::unwrap_used)] // Each only passes a format and a C string, as an app does.
use ddb_media::*;
use std::{ffi::{CStr, CString}, os::unix::process::ExitStatusExt, process::Command, ptr::{null, null_mut}};

fn get(format: Format, name: &str) -> (Option<i32>, Option<i64>) {
    let (name, mut small, mut large) = (CString::new(name).unwrap(), 7, 7);
    let (is_small, is_large) = unsafe { (AMediaFormat_getInt32(format, name.as_ptr(), &mut small), AMediaFormat_getInt64(format, name.as_ptr(), &mut large)) };
    assert!((is_small || small == 7) && (is_large || large == 7));
    (is_small.then_some(small), is_large.then_some(large))
}
fn set(format: Format, name: &str, value: i64) { unsafe { AMediaFormat_setInt64(format, CString::new(name).unwrap().as_ptr(), value) } }

#[test]
fn numbers_have_names() {
    let (format, other) = (AMediaFormat_new(), AMediaFormat_new());
    unsafe { AMediaFormat_setInt32(format, c"width".as_ptr(), -5) }
    set(format, "wide", i64::MIN);
    assert_eq!([get(format, "width"), get(format, "wide"), get(format, "wid"), get(format, "widths"), get(format, ""), get(other, "width")], [(Some(-5), None), (None, Some(i64::MIN)), (None, None), (None, None), (None, None), (None, None)]);
    // A new value can be of the other kind.
    set(format, "width", 6);
    assert_eq!((get(format, "width"), get(format, "wide")), ((None, Some(6)), (None, Some(i64::MIN))));
    let long = "n".repeat(95);
    set(format, &long, 1);
    assert_eq!((get(format, &long), get(format, &long[1..]), get(format, &"n".repeat(96))), ((None, Some(1)), (None, None), (None, None)));
    for i in 3..32 { set(format, &i.to_string(), i); }
    assert!((3..32).all(|i| get(format, &i.to_string()).1 == Some(i)) && get(format, "32").1.is_none());
    set(format, "3", 4);
    unsafe {
        assert!(!AMediaFormat_getInt64(format, c"3".as_ptr(), null_mut()) && !AMediaFormat_getInt64(null_mut(), c"3".as_ptr(), &mut 0) && !AMediaFormat_getInt64(format, null(), &mut 0));
        assert_eq!((AMediaFormat_delete(format), AMediaFormat_delete(other), AMediaFormat_delete(null_mut())), (0, 0, 0));
    }
}

#[test]
fn a_value_that_cannot_be_kept_ends_the_app() {
    // The test starts itself again for each case.
    if let Ok(case) = std::env::var("DDB_MEDIA_CASE") {
        let format = AMediaFormat_new();
        match case.as_str() {
            "fine" => set(format, &"n".repeat(95), 1),
            "long" => set(format, &"n".repeat(96), 1),
            "empty" => set(format, "", 1),
            "null" => unsafe { AMediaFormat_setInt32(format, null(), 1) },
            "text" => unsafe { AMediaFormat_setString(format, c"a".as_ptr(), null()) },
            "buffer" => unsafe { AMediaFormat_setBuffer(format, c"a".as_ptr(), null(), 1) },
            "none" => set(null_mut(), "a", 1),
            _ => for i in 0..33 { set(format, &i.to_string(), i); },
        }
        return;
    }
    for case in ["fine", "long", "empty", "null", "none", "full", "text", "buffer"] {
        let mut command = Command::new("prlimit");
        command.args(["--core=1", "--"]).arg(std::env::current_exe().unwrap()).args(["a_value_that_cannot_be_kept_ends_the_app", "--exact"]).env("DDB_MEDIA_CASE", case);
        assert_eq!(command.output().unwrap().status.signal(), (case != "fine").then_some(6), "{case}");
    }
}

#[test]
fn values_can_be_texts_and_buffers_too() {
    let format = AMediaFormat_new();
    let text = |name: &CStr| unsafe { let mut out = null(); AMediaFormat_getString(format, name.as_ptr(), &mut out).then(|| CStr::from_ptr(out).to_str().unwrap().to_owned()) };
    let buffer = |name: &CStr| unsafe { let (mut out, mut size) = (null_mut(), 0); AMediaFormat_getBuffer(format, name.as_ptr(), &mut out, &mut size).then(|| std::slice::from_raw_parts(out.cast::<u8>(), size).to_vec()) };
    unsafe {
        AMediaFormat_setString(format, c"mime".as_ptr(), c"video/avc".as_ptr());
        AMediaFormat_setBuffer(format, c"csd-0".as_ptr(), [1u8, 0, 2].as_ptr().cast(), 3);
        AMediaFormat_setBuffer(format, c"csd-1".as_ptr(), null(), 0);
        AMediaFormat_setFloat(format, c"rate".as_ptr(), -2.5);
        assert_eq!((text(c"mime"), text(c"csd-0"), text(c"rate"), text(c"none")), (Some("video/avc".into()), None, None, None));
        assert_eq!((buffer(c"csd-0"), buffer(c"csd-1"), buffer(c"mime"), buffer(c"none")), (Some(vec![1, 0, 2]), Some(vec![]), None, None));
        let mut rate = 0.0;
        assert!(AMediaFormat_getFloat(format, c"rate".as_ptr(), &mut rate) && rate == -2.5 && get(format, "rate") == (None, None));
        assert!(!AMediaFormat_getBuffer(format, c"csd-0".as_ptr(), &mut null_mut(), null_mut()) && !AMediaFormat_getBuffer(format, c"csd-0".as_ptr(), null_mut(), &mut 0) && !AMediaFormat_getString(format, c"mime".as_ptr(), null_mut()));
        // Another value takes its place.
        AMediaFormat_setString(format, c"mime".as_ptr(), c"".as_ptr());
        AMediaFormat_setInt32(format, c"csd-0".as_ptr(), 4);
        assert_eq!((text(c"mime"), buffer(c"csd-0"), get(format, "csd-0")), (Some(String::new()), None, (Some(4), None)));
        AMediaFormat_delete(format);
    }
}

#[test]
fn nothing_can_be_decoded() {
    unsafe {
        let (extractor, source) = (AMediaExtractor_new(), AMediaDataSource_new());
        assert!(!extractor.is_null() && !source.is_null());
        assert_eq!((AMediaExtractor_setDataSourceCustom(extractor, source), AMediaExtractor_setDataSourceFd(extractor, 0, 0, 1), AMediaExtractor_getTrackCount(extractor)), (-10_002, -10_002, 0));
        assert!(!AMediaExtractor_advance(extractor) && AMediaExtractor_getTrackFormat(extractor, 0).is_null());
        assert_eq!(AMediaExtractor_delete(extractor), 0);
        AMediaDataSource_delete(source);
    }
    assert!(AMediaCodec_createDecoderByType(c"video/avc".as_ptr()).is_null() && AMediaCodec_createEncoderByType(c"video/avc".as_ptr()).is_null());
}
