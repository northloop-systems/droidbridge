//! The authored Rust ABI witness runs as a separate peer of the signed service.
use std::ffi::c_void;
use ddb_asset_abi::{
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
    println!("Native Rust AAsset ABI via inherited pipes: split-only bytes, seek, EOF, stale handle and revocation verified");
}
