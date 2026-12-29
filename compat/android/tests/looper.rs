#![allow(clippy::undocumented_unsafe_blocks, clippy::multiple_unsafe_ops_per_block, clippy::unwrap_used)] // Each only passes places for the results, or a callback from here.
use ddb_android::{looper::*, sensors::*, Handle};
use std::{collections::HashSet, ffi::c_void, fs::File, io::{Read, Write}, os::fd::AsRawFd, ptr::{null, null_mut, without_provenance_mut}, sync::{atomic::{AtomicI32, AtomicU32, Ordering}, mpsc, Mutex}, thread, time::{Duration, Instant}};

/// There is room for 16 loopers, and a test may count them.
static ONE: Mutex<()> = Mutex::new(());
/// Each test has a new thread, so it has no looper yet. All are gone after it.
fn test(work: impl FnOnce() + Send + 'static) { let _one = ONE.lock().unwrap_or_else(|one| one.into_inner()); if let Err(why) = thread::spawn(work).join() { std::panic::resume_unwind(why); } }

/// The result, file, events and data.
fn once(milliseconds: i32) -> (i32, i32, i32, usize) {
    let (mut fd, mut events, mut data) = (7, 7, without_provenance_mut(7));
    let result = unsafe { ALooper_pollOnce(milliseconds, &mut fd, &mut events, &mut data) };
    (result, fd, events, data.addr())
}
fn all(milliseconds: i32) -> i32 { unsafe { ALooper_pollAll(milliseconds, null_mut(), null_mut(), null_mut()) } }
fn add(looper: Handle, file: &impl AsRawFd, ident: i32, events: i32, data: usize) -> i32 { unsafe { ALooper_addFd(looper, file.as_raw_fd(), ident, events, None, without_provenance_mut(data)) } }
fn call(looper: Handle, file: &impl AsRawFd, callback: Callback, data: Handle) -> i32 { unsafe { ALooper_addFd(looper, file.as_raw_fd(), 0, 1, Some(callback), data) } }
/// For reading and for writing. No other program gets these.
fn pipe() -> (File, File) { let (from, to) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).unwrap(); (from.into(), to.into()) }
fn ready() -> (File, File) { let (from, mut to) = pipe(); to.write_all(b"x").unwrap(); (from, to) }
const NOTHING: (i32, i32, i32, usize) = (TIMEOUT, 0, 0, 0);

#[test]
fn a_thread_has_one() { test(|| {
    assert!(ALooper_forThread().is_null() && ALooper_prepare(2).is_null() && ALooper_prepare(-1).is_null());
    assert_eq!((once(0), all(0)), ((ERROR, 0, 0, 0), ERROR));
    let own = ALooper_prepare(1);
    assert!(!own.is_null() && ALooper_forThread() == own && ALooper_prepare(0) == own);
    let own = own.addr();
    thread::spawn(move || assert!(ALooper_forThread().is_null() && ALooper_prepare(0).addr() != own)).join().unwrap();
    for wrong in [null_mut(), without_provenance_mut(5), without_provenance_mut(usize::MAX)] {
        ALooper_acquire(wrong);
        ALooper_release(wrong);
        ALooper_wake(wrong);
        let (from, _to) = ready();
        assert_eq!((add(wrong, &from, 0, 1, 0), ALooper_removeFd(wrong, from.as_raw_fd())), (-1, -1));
    }
}); }

#[test]
fn files_become_ready() { test(|| {
    let own = ALooper_prepare(1);
    let start = Instant::now();
    assert_eq!((once(0), once(20), all(20)), (NOTHING, NOTHING, TIMEOUT));
    assert!((40..5000).contains(&start.elapsed().as_millis()));

    let ((mut from, mut to), (second, _to)) = (pipe(), ready());
    assert_eq!((add(own, &from, 3, 1, 30), once(0)), (1, NOTHING));
    to.write_all(b"x").unwrap();
    assert_eq!((once(-1), once(0)), ((3, from.as_raw_fd(), 1, 30), (3, from.as_raw_fd(), 1, 30)));
    // Each comes once before any comes again.
    assert_eq!(add(own, &second, 4, 1, 40), 1);
    let (a, b) = ((3, from.as_raw_fd(), 1, 30), (4, second.as_raw_fd(), 1, 40));
    assert_eq!((once(0), once(0), once(0)), (a, b, a));
    // What was found, but removed or replaced since, does not come.
    assert_eq!((ALooper_removeFd(own, second.as_raw_fd()), ALooper_removeFd(own, second.as_raw_fd())), (1, 0));
    assert_eq!((once(0), add(own, &from, 5, 1, 50), once(0)), (a, 1, (5, from.as_raw_fd(), 1, 50)));
    // Nobody needs to know the details.
    assert_eq!(all(0), 5);
    assert_eq!(from.read(&mut [0; 9]).unwrap(), 1);
    assert_eq!(once(0), NOTHING);
    drop(to);
    assert_eq!(once(0), (5, from.as_raw_fd(), 8, 50), "the other end is closed");
    ALooper_removeFd(own, from.as_raw_fd());

    let (from, to) = pipe();
    assert_eq!((add(own, &to, 6, 2, 0), once(0)), (1, (6, to.as_raw_fd(), 2, 0)));
    drop(from);
    assert_eq!(once(0), (6, to.as_raw_fd(), 2 | 4, 0), "nobody reads it");
    // The app closed it too early.
    let number = to.as_raw_fd();
    drop(to);
    assert_eq!(once(0), (6, number, 16, 0));
    assert_eq!((ALooper_removeFd(own, number), ALooper_removeFd(own, -1), once(0)), (1, -1, NOTHING));
}); }

#[test]
fn wrong_files_are_refused() { test(|| {
    let own = ALooper_prepare(0);
    let (from, _to) = ready();
    assert_eq!(add(own, &from, 1, 1, 0), -1, "this one needs callbacks");
    unsafe extern "C" fn never(_: i32, _: i32, _: Handle) -> i32 { panic!() }
    for events in [0, 4, 32, 33, -1] { assert_eq!(unsafe { ALooper_addFd(own, from.as_raw_fd(), 1, events, Some(never), null_mut()) }, -1); }
    for fd in [-1, 1000] { assert_eq!(unsafe { ALooper_addFd(own, fd, 1, 1, Some(never), null_mut()) }, -1); }
    thread::spawn(move || {
        let own = ALooper_prepare(1);
        let files = [0; 33].map(|_| pipe());
        assert_eq!(add(own, &from, -1, 1, 0), -1, "a negative one has another meaning");
        for (from, _) in &files[..32] { assert_eq!(add(own, from, 1, 1, 0), 1); }
        assert_eq!((add(own, &files[32].0, 1, 1, 0), add(own, &files[5].0, 1, 1, 0)), (-1, 1), "no room");
        ALooper_removeFd(own, files[3].0.as_raw_fd());
        assert_eq!(add(own, &files[32].0, 1, 1, 0), 1);
    }).join().unwrap();
}); }

/// What the callbacks got.
static CALLS: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
unsafe extern "C" fn keep(fd: i32, events: i32, count: Handle) -> i32 {
    CALLS.lock().unwrap().push((fd, events));
    // It is as many times as it is still wanted.
    let count = unsafe { &*count.cast::<AtomicI32>() };
    count.fetch_sub(1, Ordering::Relaxed) - 1
}
unsafe extern "C" fn wake_after(fd: i32, events: i32, count: Handle) -> i32 {
    let left = unsafe { keep(fd, events, count) };
    if left == 0 { ALooper_wake(ALooper_forThread()); }
    left
}
#[test]
fn callbacks_are_called() { test(|| {
    let own = ALooper_prepare(1);
    let ((a, _a), (b, _b), (c, _c)) = (ready(), ready(), ready());
    let left = [2, 1].map(AtomicI32::new);
    let data = left.each_ref().map(|left| std::ptr::from_ref(left).cast_mut().cast::<c_void>());
    assert_eq!((call(own, &a, keep, data[0]), call(own, &b, keep, data[1])), (1, 1));
    assert_eq!((once(0), once(0), once(0)), ((CALLBACK, 0, 0, 0), (CALLBACK, 0, 0, 0), NOTHING));
    let (a, b) = ((a.as_raw_fd(), 1), (b.as_raw_fd(), 1));
    assert_eq!(std::mem::take(&mut *CALLS.lock().unwrap()), [a, b, a]);
    // With both kinds, the callbacks come first and the other one is the result.
    left[0].store(1, Ordering::Relaxed);
    assert_eq!((unsafe { ALooper_addFd(own, a.0, 0, 1, Some(keep), data[0]) }, add(own, &c, 9, 1, 0)), (1, 1));
    assert_eq!((once(0), CALLS.lock().unwrap().len()), ((9, c.as_raw_fd(), 1, 0), 1));
    ALooper_removeFd(own, c.as_raw_fd());
    // Waiting for all goes on after a callback, but not for longer.
    left[1].store(i32::MAX, Ordering::Relaxed);
    assert_eq!(unsafe { ALooper_addFd(own, b.0, 0, 1, Some(keep), data[1]) }, 1);
    let start = Instant::now();
    assert_eq!(all(30), TIMEOUT);
    assert!((30..5000).contains(&start.elapsed().as_millis()));
    left[1].store(3, Ordering::Relaxed);
    assert_eq!(unsafe { ALooper_addFd(own, b.0, 0, 1, Some(wake_after), data[1]) }, 1);
    assert_eq!((all(-1), left[1].load(Ordering::Relaxed)), (WAKE, 0));
}); }

/// This one waits itself, and replaces and removes files.
unsafe extern "C" fn meddle(fd: i32, _: i32, other: Handle) -> i32 {
    static CALLS: AtomicU32 = AtomicU32::new(0);
    assert_eq!(CALLS.fetch_add(1, Ordering::Relaxed), 0, "the other one was removed");
    assert_eq!(once(0), (ERROR, 0, 0, 0));
    let own = ALooper_forThread();
    assert_eq!((ALooper_removeFd(own, other.addr() as i32), ALooper_removeFd(own, fd)), (1, 1));
    // The new one stays, although this returns zero.
    assert_eq!(unsafe { ALooper_addFd(own, fd, 8, 1, None, null_mut()) }, 1);
    0
}
#[test]
fn a_callback_can_change_the_files() { test(|| {
    let own = ALooper_prepare(1);
    let ((a, _a), (b, _b)) = (ready(), ready());
    let other = |file: &File| without_provenance_mut(file.as_raw_fd() as usize);
    assert_eq!((call(own, &a, meddle, other(&b)), call(own, &b, meddle, other(&a))), (1, 1));
    assert_eq!((once(0).0, once(0).0, all(0)), (CALLBACK, 8, 8));
}); }

#[test]
fn other_threads_wake_it() { test(|| {
    let own = ALooper_prepare(1);
    ALooper_wake(own);
    ALooper_wake(own);
    assert_eq!((once(-1).0, once(0)), (WAKE, NOTHING));
    let ((from, _to), address) = (ready(), own.addr());
    let other = thread::spawn(move || {
        let looper = without_provenance_mut(address);
        for step in 0..4 {
            thread::sleep(Duration::from_millis(30));
            match step {
                0 => ALooper_wake(looper),
                1 => assert_eq!(add(looper, &from, 2, 1, 0), 1),
                2 => { let (idle, _to) = pipe(); add(looper, &idle, 3, 1, 0); ALooper_removeFd(looper, idle.as_raw_fd()); }
                _ => ALooper_wake(looper),
            }
        }
        from.as_raw_fd()
    });
    // A new file is found at once, or by the next wait.
    let seen: Vec<_> = std::iter::from_fn(|| Some(once(-1))).take(2).collect();
    assert_eq!(seen[0].0, WAKE);
    let next = if seen[1].0 == WAKE { once(-1) } else { seen[1] };
    assert_eq!(next.0, 2);
    let fd = other.join().unwrap();
    assert_eq!(next.1, fd);
}); }

#[test]
fn one_that_is_held_outlives_its_thread() { test(|| {
    let (tell, told) = mpsc::channel();
    let thread = |hold: bool, tell: mpsc::Sender<usize>| thread::spawn(move || {
        let own = ALooper_prepare(1);
        if hold { ALooper_acquire(own); }
        // One release too many does nothing.
        ALooper_acquire(own);
        ALooper_release(own);
        if !hold { ALooper_release(own); }
        assert_eq!(ALooper_forThread(), own);
        tell.send(own.addr()).unwrap();
    }).join().unwrap();
    // More than there is room for, so each has to go away.
    for _ in 0..40 { thread(false, tell.clone()); }
    for _ in 0..16 { thread(true, tell.clone()); }
    assert!(ALooper_prepare(1).is_null(), "no room");
    let all: Vec<Handle> = told.try_iter().map(without_provenance_mut).collect();
    assert_eq!((all.len(), all.iter().collect::<HashSet<_>>().len()), (56, 56));
    let (from, _to) = ready();
    ALooper_wake(all[40]);
    assert_eq!((add(all[40], &from, 1, 1, 0), ALooper_removeFd(all[40], from.as_raw_fd())), (-1, -1), "nobody waits any more");
    for own in &all { ALooper_release(*own); }
    let own = ALooper_prepare(1);
    assert!(!own.is_null() && !all.contains(&own));
}); }

#[test]
fn there_are_no_sensors() { test(|| {
    let (manager, own) = (ASensorManager_getInstance(), ALooper_prepare(1));
    let mut list: *const Handle = without_provenance_mut(8);
    assert_eq!(unsafe { (ASensorManager_getSensorList(own, &mut list), ASensorManager_getSensorList(manager, null_mut()), ASensorManager_getSensorList(manager, &mut list)) }, (-22, -22, 0));
    assert!(!manager.is_null() && list.is_null() && ASensorManager_getDefaultSensor(manager, 1).is_null());
    let make = |manager, looper, ident| ASensorManager_createEventQueue(manager, looper, ident, null(), null_mut());
    assert!(make(null_mut(), own, 1).is_null() && make(manager, null_mut(), 1).is_null() && make(manager, manager, 1).is_null() && make(manager, own, -1).is_null());
    let queues = [0; 8].map(|_| make(manager, own, 1));
    assert!(queues.iter().all(|queue| !queue.is_null()) && make(manager, own, 1).is_null());
    assert_eq!((ASensorEventQueue_hasEvents(queues[7]), ASensorEventQueue_getEvents(queues[7], null_mut(), 5), once(0)), (0, 0, NOTHING));
    assert_eq!((ASensorManager_destroyEventQueue(own, queues[0]), ASensorManager_destroyEventQueue(manager, queues[0]), ASensorManager_destroyEventQueue(manager, queues[0])), (-22, 0, -22));
    assert_eq!((ASensorEventQueue_hasEvents(queues[0]), ASensorEventQueue_getEvents(queues[0], null_mut(), 5)), (-22, -22));
    // A callback can do without a number.
    let queue = ASensorManager_createEventQueue(manager, own, -1, manager, null_mut());
    assert!(!queue.is_null() && !queues.contains(&queue));
    // The queues hold the looper after its thread is gone.
    for queue in queues[1..].iter().chain([&queue]) { assert_eq!(ASensorManager_destroyEventQueue(manager, *queue), 0); }
    assert_eq!([ASensorEventQueue_enableSensor(queue, own), ASensorEventQueue_disableSensor(queue, own), ASensorEventQueue_setEventRate(queue, own, 1), ASensor_getMinDelay(own)], [-22; 4]);
    assert!(ASensor_getName(own).is_null() && ASensor_getVendor(own).is_null() && ASensor_getResolution(own).is_nan() && ASensor_getType(own) == -1);
}); }
