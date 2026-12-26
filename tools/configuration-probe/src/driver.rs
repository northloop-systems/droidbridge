#![no_std]

use core::ffi::c_void;
use core::ptr;

type Config = *mut c_void;
extern "C" {
    fn AConfiguration_new() -> Config;
    fn AConfiguration_delete(config: Config);
    fn AConfiguration_copy(dest: Config, source: Config);
    fn AConfiguration_diff(a: Config, b: Config) -> i32;
    fn AConfiguration_getOrientation(config: Config) -> i32;
    fn AConfiguration_getDensity(config: Config) -> i32;
    fn AConfiguration_getSdkVersion(config: Config) -> i32;
    fn AConfiguration_setOrientation(config: Config, value: i32);
    fn AConfiguration_setDensity(config: Config, value: i32);
    fn AConfiguration_setSdkVersion(config: Config, value: i32);
}

#[no_mangle]
pub extern "C" fn ddb_configuration_driver() -> i32 {
    // SAFETY: these C APIs treat Config values exclusively as opaque tokens.
    unsafe {
        let a = AConfiguration_new();
        let b = AConfiguration_new();
        if a.is_null() || b.is_null() || a == b || AConfiguration_diff(a,b) != 0 {
            return 10;
        }
        if AConfiguration_getOrientation(a) != 0 || AConfiguration_getDensity(a) != 0 || AConfiguration_getSdkVersion(a) != 0 {
            return 11;
        }
        AConfiguration_setOrientation(a, 2);
        AConfiguration_setDensity(a, 480);
        AConfiguration_setSdkVersion(a, 35);
        if AConfiguration_diff(a,b) != 0x0580 {
            return 12;
        }
        AConfiguration_copy(b,a);
        if AConfiguration_diff(a,b) != 0 || AConfiguration_getOrientation(b) != 2
            || AConfiguration_getDensity(b) != 480 || AConfiguration_getSdkVersion(b) != 35 {
            return 13;
        }
        AConfiguration_delete(a);
        let fresh = AConfiguration_new();
        if fresh.is_null() || fresh == a || fresh == b || AConfiguration_getDensity(fresh) != 0 {
            return 14;
        }
        AConfiguration_setDensity(a, 320);
        AConfiguration_copy(b,a);
        AConfiguration_setOrientation(b, -1);
        AConfiguration_setSdkVersion(b, 65536);
        AConfiguration_delete(a);
        let invalid = ptr::without_provenance_mut(usize::MAX);
        if AConfiguration_getSdkVersion(a) != -1 || AConfiguration_diff(invalid,b) != -1
            || AConfiguration_getOrientation(b) != 2 || AConfiguration_getSdkVersion(b) != 35
            || AConfiguration_getDensity(fresh) != 0 {
            return 15;
        }
        let mut extras = [ptr::null_mut(); 14];
        for handle in &mut extras {
            *handle = AConfiguration_new();
            if handle.is_null() {
                return 16;
            }
        }
        if !AConfiguration_new().is_null() {
            return 17;
        }
        for handle in extras {
            AConfiguration_delete(handle);
        }
        AConfiguration_delete(b);
        AConfiguration_delete(fresh);
        let last = AConfiguration_new();
        if last.is_null() || AConfiguration_getSdkVersion(last) != 0 || AConfiguration_getSdkVersion(b) != -1 {
            return 18;
        }
        AConfiguration_delete(last);
    }
    0
}
