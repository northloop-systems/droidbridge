#![allow(clippy::unwrap_used)]
use ddb_android::{configuration::*, Handle};
use std::{collections::HashSet, ptr::{null_mut, without_provenance_mut}, sync::{Barrier, Mutex}, thread};

/// There is one table for all apps, so only one test uses it at a time.
static ONE: Mutex<()> = Mutex::new(());

fn set(config: Handle, orientation: i32, density: i32, sdk: i32) {
    AConfiguration_setOrientation(config, orientation);
    AConfiguration_setDensity(config, density);
    AConfiguration_setSdkVersion(config, sdk);
}
fn values(config: Handle) -> (i32, i32, i32) { (AConfiguration_getOrientation(config), AConfiguration_getDensity(config), AConfiguration_getSdkVersion(config)) }

#[test]
fn values_are_kept_and_compared() {
    let _one = ONE.lock();
    let (a, b) = (AConfiguration_new(), AConfiguration_new());
    assert_eq!((values(a), values(b), AConfiguration_diff(a, b)), ((0, 0, 0), (0, 0, 0), 0));
    for orientation in 0..=3 { for density in [0, 1, 160, 65535] { for sdk in [0, 21, 65535] {
        set(a, orientation, density, sdk);
        assert_eq!((values(a), values(b)), ((orientation, density, sdk), (0, 0, 0)));
        let differ = i32::from(orientation != 0) * 0x80 + i32::from(density != 0) * 0x100 + i32::from(sdk != 0) * 0x400;
        assert_eq!((AConfiguration_diff(a, b), AConfiguration_diff(b, a), AConfiguration_diff(a, a)), (differ, differ, 0));
    } } }
    AConfiguration_copy(b, a);
    AConfiguration_copy(b, b);
    AConfiguration_setDensity(a, 5);
    for wrong in [i32::MIN, -1, 65536, i32::MAX] { set(b, wrong, wrong, wrong); }
    AConfiguration_setOrientation(b, 4);
    assert_eq!((values(b), AConfiguration_diff(a, b)), ((3, 65535, 65535), 0x100));

    AConfiguration_delete(a);
    let new = AConfiguration_new();
    for wrong in [a, null_mut(), without_provenance_mut(1), without_provenance_mut(usize::MAX)] {
        set(wrong, 1, 1, 1);
        AConfiguration_copy(b, wrong);
        AConfiguration_copy(wrong, b);
        AConfiguration_delete(wrong);
        assert_eq!((values(wrong), AConfiguration_diff(wrong, b), AConfiguration_diff(b, wrong), AConfiguration_diff(wrong, wrong)), ((-1, -1, -1), -1, -1, -1));
        assert_eq!((values(b), values(new)), ((3, 65535, 65535), (0, 0, 0)));
    }
    AConfiguration_delete(new);
    AConfiguration_delete(b);
}

#[test]
fn threads_share_sixteen() {
    let _one = ONE.lock();
    let all = Barrier::new(16);
    let is_full = || { all.wait(); let new = AConfiguration_new(); all.wait(); new.is_null() };
    let is_full = &is_full;
    let handles = thread::scope(|scope| {
        let threads: Vec<_> = (0..16).map(|i| scope.spawn(move || {
            let own = AConfiguration_new();
            assert!(!own.is_null());
            AConfiguration_setDensity(own, i);
            assert!(is_full());
            assert_eq!(AConfiguration_getDensity(own), i);
            AConfiguration_delete(own);
            own.addr()
        })).collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).collect::<HashSet<_>>()
    });
    assert_eq!(handles.len(), 16);
    // An old handle never works again, however often its place is used.
    for _ in 0..1000 {
        let new = AConfiguration_new();
        assert!(!handles.contains(&new.addr()));
        AConfiguration_delete(new);
    }
}
