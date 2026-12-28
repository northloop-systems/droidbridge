//! Real signed broker test for repeated installed native scope leases.
//! Actual HotSpot reference identity is additionally tested in signed APK launch.
use std::{ffi::{c_void, CStr}, ptr};
use ddb_asset_abi::{
    AAssetManager_openDir, AAssetDir_getNextFileName, AAssetDir_rewind,
    AAsset_close, AAsset_getLength64, AAsset_read, AAsset_seek64, AAssetManager_fromJava, AAssetManager_open,
    inherited_pipe::{ddb_installed_asset_session_start, ddb_installed_asset_scope_begin,
                     ddb_installed_asset_scope_end, ddb_installed_asset_session_end},
};

fn main() {
    let (mut env, mut first, mut next, mut foreign) = (0u8, 0u8, 0u8, 0u8);
    let env = (&mut env as *mut u8).cast::<c_void>();
    let first = (&mut first as *mut u8).cast::<c_void>();
    let next = (&mut next as *mut u8).cast::<c_void>();
    let foreign = (&mut foreign as *mut u8).cast::<c_void>();
    assert!(AAssetManager_fromJava(env, first).is_null());
    assert_eq!(ddb_installed_asset_session_start(), 0);
    assert!(AAssetManager_fromJava(env, first).is_null());
    assert_eq!(unsafe { ddb_installed_asset_scope_begin(env, first) }, 0);
    let manager = AAssetManager_fromJava(env, first);
    assert!(!manager.is_null());
    assert!(AAssetManager_fromJava(foreign, first).is_null());
    assert!(AAssetManager_fromJava(env, foreign).is_null());
    assert!(AAssetManager_fromJava(ptr::null_mut(), first).is_null());
    assert_eq!(unsafe { ddb_installed_asset_scope_begin(env, next) }, -1);
    let path = b"split/only.txt\0";
    let asset = unsafe { AAssetManager_open(manager, path.as_ptr().cast(), 2) };
    let dir = unsafe { AAssetManager_openDir(manager, b"split\0".as_ptr().cast()) };
    assert!(!asset.is_null() && !dir.is_null());
    assert_eq!(AAsset_getLength64(asset), 5);
    assert_eq!(AAsset_seek64(asset, -3, 2), 2);
    let mut bytes = [0u8; 8];
    assert_eq!(unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), bytes.len()) }, 3);
    assert_eq!(&bytes[..3], b"DB!");
    let name = unsafe { AAssetDir_getNextFileName(dir) };
    assert!(!name.is_null());
    assert_eq!(unsafe { CStr::from_ptr(name).to_bytes() }, b"bulk.bin");
    assert_eq!(unsafe { ddb_installed_asset_scope_end(foreign, first) }, -1);
    assert_eq!(ddb_installed_asset_session_end(), -1);
    // Intentionally leave the two live remote handles. Trusted scope end
    // must really close both and allow the following validated scope to open.
    assert_eq!(unsafe { ddb_installed_asset_scope_end(env, first) }, 0);
    assert!(AAssetManager_fromJava(env, first).is_null());
    assert_eq!(AAsset_getLength64(asset), -1);
    assert_eq!(unsafe { AAsset_read(asset, bytes.as_mut_ptr().cast(), bytes.len()) }, -1);
    assert!(unsafe { AAssetDir_getNextFileName(dir) }.is_null());
    assert!(unsafe { AAssetManager_open(manager, path.as_ptr().cast(), 2) }.is_null());
    assert_eq!(unsafe { ddb_installed_asset_scope_begin(env, next) }, 0);
    let manager2 = AAssetManager_fromJava(env, next);
    assert!(!manager2.is_null() && manager2 != manager);
    assert!(AAssetManager_fromJava(env, first).is_null());
    let asset2 = unsafe { AAssetManager_open(manager2, path.as_ptr().cast(), 2) };
    assert!(!asset2.is_null() && asset2 != asset);
    let dir2 = unsafe { AAssetManager_openDir(manager2, b"split\0".as_ptr().cast()) };
    assert!(!dir2.is_null() && dir2 != dir);
    AAssetDir_rewind(dir2);
    let name = unsafe { AAssetDir_getNextFileName(dir2) };
    assert!(!name.is_null());
    assert_eq!(unsafe { CStr::from_ptr(name).to_bytes() }, b"bulk.bin");
    assert_eq!(unsafe { AAsset_read(asset2, bytes.as_mut_ptr().cast(), bytes.len()) }, 5);
    assert_eq!(&bytes[2..5], b"DB!");
    assert_eq!(unsafe { AAsset_read(asset2, bytes.as_mut_ptr().cast(), 1) }, 0);
    unsafe { AAsset_close(asset2) };
    assert_eq!(unsafe { ddb_installed_asset_scope_end(env, next) }, 0);
    assert_eq!(ddb_installed_asset_session_end(), 0);
    assert_eq!(ddb_installed_asset_session_start(), -1);
    println!("Installed native AAsset: repeated authenticated scope, exact bytes, strict env and real handle retirement");
}
