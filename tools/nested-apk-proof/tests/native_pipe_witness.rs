//! The authored Rust ABI witness runs as a separate peer of the signed service.
use std::ffi::c_void;
use ddb_asset_abi::{
    AAssetManager_openDir, AAssetDir_getNextFileName, AAssetDir_rewind, AAssetDir_close,
    AAsset_close, AAsset_getLength64, AAsset_read, AAsset_seek64, AAssetManager_fromJava, AAssetManager_open,
    inherited_pipe::{ddb_attach_inherited_asset_service, ddb_detach_inherited_asset_service},
};

fn main() {
    let (mut handle, mut env, mut incorrect) = (0u8, 0u8, 0u8);
    let (reference, env, incorrect) = (
        (&mut handle as *mut u8).cast::<c_void>(),
        (&mut env as *mut u8).cast::<c_void>(),
        (&mut incorrect as *mut u8).cast::<c_void>(),
    );
    // This standalone ABI test intentionally uses a scoped witness identity.
    // The actual signed Activity path uses a Java ref obtained from HotSpot.
    let manager = unsafe { ddb_attach_inherited_asset_service(reference) };
    assert!(!manager.is_null());
    assert_eq!(AAssetManager_fromJava(env, reference), manager);
    assert!(AAssetManager_fromJava(env, incorrect).is_null());
    let open_dir = |path: &[u8]| unsafe { AAssetManager_openDir(manager, path.as_ptr().cast()) };
    let next = |dir| unsafe {
        let p = AAssetDir_getNextFileName(dir);
        (!p.is_null()).then(|| std::ffi::CStr::from_ptr(p).to_bytes().to_vec())
    };
    for bad in [b"/\0".as_slice(), b"split/\0", b"../split\0", b"split//x\0", b"\xff\0",
                b"base.txt\0", b"missing\0"] {
        assert!(open_dir(bad).is_null());
    }
    assert!(unsafe { AAssetManager_openDir(manager, std::ptr::null()) }.is_null());
    let root = open_dir(b"\0");
    assert_eq!(next(root).as_deref(), Some(b"base.txt".as_slice()));
    assert_eq!(next(root), None);
    AAssetDir_rewind(root);
    assert_eq!(next(root).as_deref(), Some(b"base.txt".as_slice()));
    assert_eq!(next(root), None);
    unsafe { AAssetDir_close(root) };
    let split = open_dir(b"split\0");
    assert_eq!(next(root), None);
    assert_eq!(next(split).as_deref(), Some(b"bulk.bin".as_slice()));
    assert_eq!(next(split).as_deref(), Some(b"only.txt".as_slice()));
    assert_eq!(next(split), None);
    AAssetDir_rewind(split);
    assert_eq!(next(split).as_deref(), Some(b"bulk.bin".as_slice()));
    assert_eq!(AAsset_getLength64(split), -1);
    assert_eq!(AAsset_seek64(split, 0, 0), -1);
    let name = b"split/only.txt\0";
    let asset = unsafe { AAssetManager_open(manager, name.as_ptr().cast(), 2) };
    assert!(!asset.is_null());
    assert_eq!(AAsset_getLength64(asset), 5);
    assert_eq!(AAsset_seek64(asset, -3, 2), 2);
    let mut bytes = [0u8; 8];
    assert_eq!(unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), bytes.len()) }, 3);
    assert_eq!(&bytes[..3], b"DB!");
    assert_eq!(unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), bytes.len()) }, 0);
    unsafe { AAsset_close(asset) };
    assert_eq!(unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), bytes.len()) }, -1);
    assert_eq!(unsafe { ddb_detach_inherited_asset_service(manager) }, 0);
    assert!(AAssetManager_fromJava(env, reference).is_null());
    assert_eq!(next(split), None);
    assert!(open_dir(b"\0").is_null());
    println!("Native Rust AAsset ABI via inherited pipes: split-only bytes, seek, EOF, stale handle and revocation verified");
}
