//! An app that reads its own files. Without an argument, it uses all functions with
//! files that are right. With `wrong`, it goes on until an answer is not, and says where.
#![allow(clippy::undocumented_unsafe_blocks, clippy::multiple_unsafe_ops_per_block, clippy::unwrap_used)] // Each only passes C strings and buffers, as an app does.
use ddb_android::{assets::*, Handle};
use std::{ffi::{CStr, CString}, ptr::{null, null_mut, without_provenance_mut}, thread};

// Java's references are only compared.
const fn java(number: usize) -> Handle { without_provenance_mut(number * 8) }
const ENV: Handle = java(1);
const FIRST: Handle = java(2);
const NEXT: Handle = java(3);
const OTHER: Handle = java(4);

fn open(manager: Handle, path: &str) -> Handle { unsafe { AAssetManager_open(manager, CString::new(path).unwrap().as_ptr(), 2) } }
fn folder(manager: Handle, path: &str) -> Handle { unsafe { AAssetManager_openDir(manager, CString::new(path).unwrap().as_ptr()) } }
fn read(asset: Handle, count: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0; count];
    let got = unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), count) };
    bytes.truncate(usize::try_from(got).ok()?);
    Some(bytes)
}
fn next(folder: Handle) -> Option<String> {
    let name = AAssetDir_getNextFileName(folder);
    (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_str().unwrap().into())
}
fn begin(manager: Handle) -> Handle {
    assert_eq!(ddb_installed_asset_scope_begin(ENV, manager), 0);
    AAssetManager_fromJava(ENV, manager)
}

fn all() {
    assert_eq!((ddb_installed_asset_scope_begin(ENV, FIRST), ddb_installed_asset_session_end()), (-1, -1), "not started");
    assert_eq!(ddb_installed_asset_session_start(), 0);
    assert!(AAssetManager_fromJava(ENV, FIRST).is_null());
    assert_eq!((ddb_installed_asset_scope_begin(null_mut(), FIRST), ddb_installed_asset_scope_begin(ENV, null_mut())), (-1, -1));

    let manager = begin(FIRST);
    assert!(!manager.is_null());
    for (env, java) in [(OTHER, FIRST), (ENV, OTHER), (null_mut(), FIRST), (ENV, null_mut())] { assert!(AAssetManager_fromJava(env, java).is_null()); }
    assert_eq!(ddb_installed_asset_scope_begin(ENV, NEXT), -1, "one at a time");

    let long = "x".repeat(1018);
    let deep = ["a"; 33].join("/");
    for path in ["/", "split/", "../split", "split//x", "./split", "a\\b", "a:b", "a\nb", &long, &deep] {
        assert!(open(manager, path).is_null() && folder(manager, path).is_null(), "{path}");
    }
    assert!(open(manager, "").is_null() && open(manager, "missing").is_null() && open(manager, "split").is_null());
    assert!(folder(manager, "missing").is_null() && folder(manager, "base.txt").is_null());
    unsafe {
        assert!(AAssetManager_open(manager, null(), 2).is_null() && AAssetManager_openDir(manager, null()).is_null());
        assert!(AAssetManager_open(manager, c"\xff".as_ptr(), 2).is_null() && AAssetManager_openDir(manager, c"\xff".as_ptr()).is_null());
        for mode in [-1, 4] { assert!(AAssetManager_open(manager, c"base.txt".as_ptr(), mode).is_null()); }
        assert!(AAssetManager_open(null_mut(), c"base.txt".as_ptr(), 2).is_null() && AAssetManager_openDir(FIRST, c"".as_ptr()).is_null());
    }

    let root = folder(manager, "");
    for _ in 0..2 {
        assert_eq!((next(root).as_deref(), next(root), next(root)), (Some("base.txt"), None, None));
        AAssetDir_rewind(root);
    }
    let split = folder(manager, "split");
    assert!(!split.is_null() && split != root);
    assert_eq!((next(split).as_deref(), next(root).as_deref(), next(split).as_deref(), next(split)), (Some("bulk.bin"), Some("base.txt"), Some("only.txt"), None));
    // A folder is not a file, and the other way round.
    let asset = open(manager, "split/only.txt");
    assert_eq!((AAsset_getLength(split), AAsset_getRemainingLength(split), AAsset_seek(split, 0, 0), read(split, 1)), (-1, -1, -1, None));
    AAssetDir_rewind(asset);
    AAssetDir_close(asset);
    AAsset_close(split);
    assert_eq!((next(asset), AAsset_getLength(asset)), (None, 5));
    AAssetDir_rewind(split);
    assert_eq!(next(split).as_deref(), Some("bulk.bin"));

    assert_eq!(read(asset, 2).unwrap(), b"LD");
    assert_eq!((AAsset_getLength64(asset), AAsset_getRemainingLength64(asset), AAsset_getRemainingLength(asset)), (5, 3, 3));
    for (offset, from) in [(-3, 1), (4, 1), (-6, 2), (1, 2), (-1, 0), (6, 0), (0, 3), (0, -1), (i64::MAX, 2), (i64::MIN, 1)] { assert_eq!(AAsset_seek64(asset, offset, from), -1); }
    assert_eq!((AAsset_seek(asset, -3, 2), read(asset, 0).unwrap().len()), (2, 0));
    assert_eq!((read(asset, 8).unwrap(), read(asset, 8).unwrap()), (b"DB!".to_vec(), Vec::new()));
    assert_eq!((AAsset_seek(asset, 1, 0), AAsset_seek(asset, 3, 1), read(asset, 1).unwrap()), (1, 4, b"!".to_vec()));
    assert_eq!(unsafe { (AAsset_read(asset, null_mut(), 1), AAsset_read(asset, null_mut(), 0)) }, (-1, 0));
    assert_eq!((AAsset_getBuffer(asset), AAsset_isAllocated(asset)), (null(), 0));
    assert_eq!((AAsset_openFileDescriptor(asset, null_mut(), null_mut()), AAsset_openFileDescriptor64(asset, null_mut(), null_mut())), (-1, -1));

    // More than fits in one answer comes in one piece all the same.
    let bulk = open(manager, "split/bulk.bin");
    let whole = read(bulk, 300_000).unwrap();
    assert_eq!((whole.len(), AAsset_seek(bulk, 131_000, 0)), (300_000, 131_000));
    assert!(read(bulk, 1000).unwrap() == whole[131_000..132_000]);
    // Four can be open.
    assert!(open(manager, "base.txt").is_null() && folder(manager, "").is_null());
    AAsset_close(bulk);
    assert_eq!((AAsset_getLength(bulk), read(bulk, 1)), (-1, None));
    AAssetDir_close(root);
    AAssetDir_close(root);
    assert_eq!(next(root), None);
    let base = open(manager, "base.txt");
    assert_eq!(read(base, 9).unwrap(), b"base");

    // Another thread can use what is open, but not start anything of its own.
    let (addresses, java) = ([manager, base].map(|handle| handle.addr()), [ENV, FIRST].map(|handle| handle.addr()));
    thread::spawn(move || {
        let ([manager, base], [env, first]) = (addresses.map(without_provenance_mut), java.map(without_provenance_mut));
        assert!(AAssetManager_fromJava(env, first).is_null());
        assert_eq!((ddb_installed_asset_scope_end(env, first), AAsset_seek(base, 0, 0)), (-1, 0));
        AAsset_close(base);
        let own = open(manager, "base.txt");
        assert_eq!(read(own, 9).unwrap(), b"base");
    }).join().unwrap();

    // Three are still open. The end of the call closes them.
    assert_eq!((ddb_installed_asset_scope_end(OTHER, FIRST), ddb_installed_asset_scope_end(ENV, NEXT), ddb_installed_asset_session_end()), (-1, -1, -1));
    assert_eq!((ddb_installed_asset_scope_end(ENV, FIRST), ddb_installed_asset_scope_end(ENV, FIRST)), (0, -1));
    assert!(AAssetManager_fromJava(ENV, FIRST).is_null() && open(manager, "base.txt").is_null());
    assert_eq!((AAsset_getLength(asset), read(asset, 1), next(split)), (-1, None, None));
    let again = begin(NEXT);
    assert!(!again.is_null() && again != manager && AAssetManager_fromJava(ENV, FIRST).is_null() && open(manager, "base.txt").is_null());
    let opened = [0; 4].map(|_| open(again, "base.txt"));
    assert!(opened.iter().all(|new| !new.is_null() && ![asset, base].contains(new)));
    assert_eq!((ddb_installed_asset_scope_end(ENV, NEXT), ddb_installed_asset_session_end()), (0, 0));
    assert_eq!((ddb_installed_asset_session_end(), ddb_installed_asset_session_start(), ddb_installed_asset_scope_begin(ENV, FIRST)), (-1, -1, -1));
    println!("all assets are as they should be");
}

/// Returns what failed.
fn wrong() -> &'static str {
    if ddb_installed_asset_session_start() != 0 { return "start"; }
    let manager = begin(FIRST);
    let asset = open(manager, "split/only.txt");
    let result = (|| {
        if asset.is_null() { return "open"; }
        if open(manager, "base.txt").is_null() { return "open again"; }
        if read(asset, 5).is_none() { return "read"; }
        let split = folder(manager, "split");
        if split.is_null() { return "folder"; }
        let [name, _] = [next(split), next(split)];
        if name.is_none() { return "name"; }
        // These cannot tell, but nothing works after them.
        let works = |what| if AAssetManager_fromJava(ENV, FIRST).is_null() { Some(what) } else { None };
        AAssetDir_rewind(split);
        if let Some(what) = works("rewind") { return what; }
        AAssetDir_close(split);
        if let Some(what) = works("close folder") { return what; }
        AAsset_close(asset);
        if let Some(what) = works("close") { return what; }
        ""
    })();
    let ended = ddb_installed_asset_scope_end(ENV, FIRST);
    if result.is_empty() {
        assert_eq!(ended, 0);
        return if ddb_installed_asset_session_end() == 0 { "nothing" } else { "end" };
    }
    // From then on, nothing works.
    assert_eq!((ended, ddb_installed_asset_scope_begin(ENV, FIRST), ddb_installed_asset_session_end(), ddb_installed_asset_session_start()), (-1, -1, -1, -1));
    assert!(open(manager, "base.txt").is_null() && folder(manager, "").is_null() && read(asset, 1).is_none());
    result
}

fn main() { if std::env::args().nth(1).is_none() { all() } else { println!("{}", wrong()) } }
