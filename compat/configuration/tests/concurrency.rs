use core::ptr;
use ddb_configuration::*;
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_allocations_and_stale_writers() {
    let thread_count = 16;
    let barrier = Arc::new(Barrier::new(thread_count + 1));
    let threads: Vec<_> = (0..thread_count)
        .map(|i| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                let handle = AConfiguration_new();
                assert!(!handle.is_null());
                AConfiguration_setDensity(handle, i as i32 + 1);
                barrier.wait();
                barrier.wait();
                assert_eq!(AConfiguration_getDensity(handle), i as i32 + 1);
                let address = handle.addr();
                AConfiguration_delete(handle);
                address
            })
        })
        .collect();
    barrier.wait();
    assert!(AConfiguration_new().is_null());
    barrier.wait();
    let addresses: std::collections::HashSet<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(addresses.len(), thread_count);

    let old = AConfiguration_new();
    let raw = old.addr();
    AConfiguration_delete(old);
    let current = AConfiguration_new();
    let start = Arc::new(Barrier::new(2));
    let worker_barrier = Arc::clone(&start);
    let writer = std::thread::spawn(move || {
        let stale = ptr::without_provenance_mut(raw);
        worker_barrier.wait();
        for _ in 0..50_000 {
            AConfiguration_setSdkVersion(stale, 65535);
            AConfiguration_delete(stale);
        }
    });
    start.wait();
    for value in 0..5000 {
        AConfiguration_setSdkVersion(current, value);
        assert_eq!(AConfiguration_getSdkVersion(current), value);
    }
    writer.join().unwrap();
    assert_eq!(AConfiguration_getSdkVersion(old), -1);
    AConfiguration_delete(current);
}
