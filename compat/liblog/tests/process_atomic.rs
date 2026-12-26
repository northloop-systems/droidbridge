use std::sync::{Arc, Barrier};

use ddb_liblog::{
    __android_log_get_minimum_priority as get_minimum,
    __android_log_set_minimum_priority as set_minimum,
};

#[test]
fn concurrent_swaps_return_each_previous_value_once() {
    // A separate integration-test executable owns its own process-wide state.
    let barrier = Arc::new(Barrier::new(7));
    let threads: Vec<_> = (2..=8)
        .map(|priority| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                set_minimum(priority)
            })
        })
        .collect();
    let mut all: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    all.push(get_minimum());
    all.sort_unstable();
    assert_eq!(all, (1..=8).collect::<Vec<_>>());
}
