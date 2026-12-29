//! `AConfiguration`: sets of values that the app fills in and compares itself.
use crate::{table::Table, Handle};
use core::ptr;
use ddb_system::Mutex;

/// How the screen is turned, its density, and the version of Android.
type Values = [i32; 3];
const MOST: Values = [3, 65535, 65535];
/// How `AConfiguration_diff` tells which of them differ.
const BITS: Values = [0x80, 0x100, 0x400];

static ALL: Mutex<Table<Values, 16>> = Mutex::new(Table::new(1));

fn get(config: Handle, which: usize) -> i32 { ALL.lock().get(config).map_or(-1, |values| values[which]) }
fn set(config: Handle, which: usize, value: i32) {
    if !(0..=MOST[which]).contains(&value) { return; }
    if let Some(values) = ALL.lock().get(config) { values[which] = value; }
}

#[no_mangle] pub extern "C" fn AConfiguration_new() -> Handle { ALL.lock().insert([0; 3]).unwrap_or(ptr::null_mut()) }
#[no_mangle] pub extern "C" fn AConfiguration_delete(config: Handle) { ALL.lock().remove(config); }
#[no_mangle]
pub extern "C" fn AConfiguration_copy(to: Handle, from: Handle) {
    let mut all = ALL.lock();
    let Some(values) = all.get(from).copied() else { return; };
    if let Some(to) = all.get(to) { *to = values; }
}
#[no_mangle]
pub extern "C" fn AConfiguration_diff(a: Handle, b: Handle) -> i32 {
    let mut all = ALL.lock();
    let (Some(a), Some(b)) = (all.get(a).copied(), all.get(b).copied()) else { return -1; };
    (0..3).filter(|&i| a[i] != b[i]).map(|i| BITS[i]).sum()
}
#[no_mangle] pub extern "C" fn AConfiguration_getOrientation(config: Handle) -> i32 { get(config, 0) }
#[no_mangle] pub extern "C" fn AConfiguration_setOrientation(config: Handle, value: i32) { set(config, 0, value); }
#[no_mangle] pub extern "C" fn AConfiguration_getDensity(config: Handle) -> i32 { get(config, 1) }
#[no_mangle] pub extern "C" fn AConfiguration_setDensity(config: Handle, value: i32) { set(config, 1, value); }
#[no_mangle] pub extern "C" fn AConfiguration_getSdkVersion(config: Handle) -> i32 { get(config, 2) }
#[no_mangle] pub extern "C" fn AConfiguration_setSdkVersion(config: Handle, value: i32) { set(config, 2, value); }
