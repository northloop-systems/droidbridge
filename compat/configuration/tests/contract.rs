use core::ptr;
use ddb_configuration::{
    AConfiguration, AConfiguration_copy as copy, AConfiguration_delete as delete,
    AConfiguration_diff as diff, AConfiguration_getDensity as density,
    AConfiguration_getOrientation as orientation, AConfiguration_getSdkVersion as sdk,
    AConfiguration_new as new, AConfiguration_setDensity as set_density,
    AConfiguration_setOrientation as set_orientation, AConfiguration_setSdkVersion as set_sdk,
};

fn values(config: *mut AConfiguration) -> (i32, i32, i32) {
    (orientation(config), density(config), sdk(config))
}

#[test]
fn independent_snapshots_masks_handle_validation_and_capacity() {
    let a = new();
    let b = new();
    assert!(!a.is_null() && !b.is_null() && a != b);
    assert_eq!(values(a), (0, 0, 0));
    assert_eq!(values(b), (0, 0, 0));
    assert_eq!(diff(a, b), 0);

    for o in 0..=3 {
        for d in [0, 1, 120, 160, 213, 240, 320, 480, 640, 65534, 65535] {
            for s in [0, 1, 21, 35, 255, 65535] {
                set_orientation(a, o);
                set_density(a, d);
                set_sdk(a, s);
                assert_eq!(values(a), (o, d, s));
                assert_eq!(values(b), (0, 0, 0));
                let mask = (i32::from(o != 0) * 0x80)
                    | (i32::from(d != 0) * 0x100)
                    | (i32::from(s != 0) * 0x400);
                assert_eq!(diff(a, b), mask);
                assert_eq!(diff(b, a), mask);
            }
        }
    }
    copy(b, a);
    assert_eq!(values(b), (3, 65535, 65535));
    assert_eq!(diff(a, b), 0);

    for input in [i32::MIN, -1, 65536, i32::MAX] {
        set_orientation(b, input);
        set_density(b, input);
        set_sdk(b, input);
        assert_eq!(values(b), (3, 65535, 65535));
    }
    set_orientation(b, 4);
    assert_eq!(values(b), (3, 65535, 65535));
    set_density(a, 0);
    assert_eq!(values(b), (3, 65535, 65535));
    assert_eq!(diff(a, b), 0x100);
    copy(b, b);
    assert_eq!(values(b), (3, 65535, 65535));

    delete(a);
    let fresh = new();
    assert!(!fresh.is_null() && fresh != a && fresh != b);
    assert_eq!(values(fresh), (0, 0, 0));
    for invalid in [ptr::null_mut(), ptr::without_provenance_mut(1), ptr::without_provenance_mut(usize::MAX), a] {
        assert_eq!(values(invalid), (-1, -1, -1));
        assert_eq!(diff(invalid, b), -1);
        assert_eq!(diff(b, invalid), -1);
        assert_eq!(diff(invalid, invalid), -1);
        copy(b, invalid);
        copy(invalid, b);
        set_orientation(invalid, 1);
        set_density(invalid, 240);
        set_sdk(invalid, 21);
        delete(invalid);
        assert_eq!(values(b), (3, 65535, 65535));
        assert_eq!(values(fresh), (0, 0, 0));
    }

    let rest: Vec<_> = (0..14).map(|_| new()).collect();
    assert!(rest.iter().all(|handle| !handle.is_null()));
    assert_eq!(rest.iter().copied().collect::<std::collections::HashSet<_>>().len(), 14);
    assert!(new().is_null());
    for handle in rest {
        delete(handle);
    }
    delete(fresh);
    delete(b);

    // Exercise repeated reuse, ensuring an old generation never revives.
    for _ in 0..512 {
        let handle = new();
        assert!(!handle.is_null() && handle != a);
        set_sdk(a, 26);
        assert_eq!(sdk(handle), 0);
        delete(handle);
        assert_eq!(sdk(handle), -1);
    }
}
