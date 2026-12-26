package android.os;

import java.io.FileDescriptor;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** Real in-process Java-thread and monotonic timer tests; no fixture app or Android runtime. */
public final class ThreadingContractTest {
    private static int passed;

    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private static void await(CountDownLatch latch) {
        try {
            check(latch.await(5, TimeUnit.SECONDS), "latch timed out");
        } catch (InterruptedException exception) {
            Thread.currentThread().interrupt();
            throw new AssertionError("test interrupted", exception);
        }
    }

    private static void join(Thread thread) {
        try {
            thread.join(5000L);
        } catch (InterruptedException exception) {
            Thread.currentThread().interrupt();
            throw new AssertionError("join interrupted", exception);
        }
        check(!thread.isAlive(), "thread did not exit: " + thread.getName());
    }

    private static void throwsType(Class<? extends Throwable> type, Runnable operation) {
        try {
            operation.run();
        } catch (Throwable actual) {
            check(type.isInstance(actual), "expected " + type + ", got " + actual);
            return;
        }
        throw new AssertionError("expected exception " + type);
    }

    private static void done(String name) {
        passed++;
        System.out.println("PASS " + name);
    }

    private static void mainOwnerAndDispatch() {
        Thread owner = Thread.currentThread();
        check(Looper.myLooper() == null && Looper.getMainLooper() == null, "initial main unbound");
        throwsType(IllegalStateException.class, Handler::new);
        throwsType(IllegalStateException.class, Looper::loop);
        throwsType(IllegalStateException.class, Looper::myQueue);
        Looper.RuntimeMain runtime = Looper.prepareMainLooperForRuntime();
        Looper looper = Looper.myLooper();
        check(Looper.getMainLooper() == looper && looper.getThread() == owner && looper.isCurrentThread(),
                "actual process-main owner");
        throwsType(IllegalStateException.class, Looper::prepare);
        throwsType(IllegalStateException.class, Looper::prepareMainLooperForRuntime);
        throwsType(IllegalStateException.class, looper::quit);
        throwsType(IllegalStateException.class, looper::quitSafely);

        List<String> trace = Collections.synchronizedList(new ArrayList<>());
        AtomicReference<Throwable> backgroundFailure = new AtomicReference<>();
        CountDownLatch dispatchEntered = new CountDownLatch(1);
        CountDownLatch crossPosted = new CountDownLatch(1);
        Handler handler = new Handler(looper, message -> {
            check(Thread.currentThread() == owner, "callback not owner");
            if (message.what == 91) {
                check(message.arg1 == 7 && message.arg2 == 8 && message.obj.equals("payload"), "message payload");
                check(message.getData().getBoolean("ready"), "bundle payload");
                trace.add("callback");
                return true;
            }
            return false;
        }) {
            @Override public void handleMessage(Message message) {
                check(Thread.currentThread() == owner && message.what == 92, "fallback handleMessage");
                trace.add("handleMessage");
            }
        };
        Thread producer = new Thread(() -> {
            try {
                check(Looper.myLooper() == null, "worker inherited main");
                throwsType(IllegalStateException.class, Looper::prepareMainLooper);
                check(Looper.myLooper() == null, "failed main bind left TLS");
                throwsType(IllegalStateException.class, () -> looper.getQueue().next());
                await(dispatchEntered);
                check(handler.post(() -> {
                    check(Thread.currentThread() == owner, "cross-thread post ran on producer");
                    trace.add("worker-post");
                }), "worker enqueue");
            } catch (Throwable error) {
                backgroundFailure.set(error);
            } finally {
                crossPosted.countDown();
            }
        }, "cross-thread-poster");
        producer.start();

        check(handler.postAtFrontOfQueue(() -> trace.add("front-old")), "old front");
        check(handler.postAtFrontOfQueue(() -> trace.add("front-new")), "new front");
        long same = SystemClock.uptimeMillis();
        check(handler.postAtTime(() -> trace.add("fifo-one"), same), "same deadline 1");
        check(handler.postAtTime(() -> trace.add("fifo-two"), same), "same deadline 2");
        Message first = handler.obtainMessage(91, 7, 8, "payload");
        first.getData().putBoolean("ready", true);
        check(handler.sendMessage(first), "message send");
        throwsType(IllegalStateException.class, () -> handler.sendMessage(first));
        throwsType(IllegalStateException.class, first::recycle);
        throwsType(IllegalStateException.class, () -> first.setTarget(handler));
        handler.obtainMessage(92).sendToTarget();
        check(handler.hasMessages(92), "sendToTarget fallback message");
        Handler async = Handler.createAsync(looper, message -> {
            check(message.isAsynchronous(), "async message flag");
            trace.add("async");
            return true;
        });
        check(async.sendEmptyMessage(93), "async send");
        check(trace.isEmpty(), "enqueue dispatched inline");

        check(handler.post(() -> {
            trace.add("dispatch");
            throwsType(IllegalStateException.class, Looper::loop);
            dispatchEntered.countDown();
            await(crossPosted);
            long deadline = SystemClock.uptimeMillis() + 20L;
            check(handler.postDelayed(() -> {
                check(SystemClock.uptimeMillis() >= deadline, "delayed message dispatched early");
                trace.add("delayed");
                check(handler.postDelayed(() -> trace.add("due-at-quit"), -5L), "negative delay clamps to due");
                check(handler.postAtTime(() -> { throw new AssertionError("future survived quit"); },
                        Long.MAX_VALUE), "future pending");
                runtime.quitSafely();
                runtime.quit(); // First quit mode remains safe drain.
                check(!handler.post(() -> { throw new AssertionError("post after quit"); }), "post rejected after safe quit");
            }, 20L), "real delayed callback");
        }), "main dispatch callback");

        Looper.loop();
        join(producer);
        check(backgroundFailure.get() == null, "background producer failed: " + backgroundFailure.get());
        check(trace.equals(Arrays.asList("front-new", "front-old", "fifo-one", "fifo-two",
                "callback", "handleMessage", "async", "dispatch", "worker-post", "delayed", "due-at-quit")),
                "actual order " + trace);
        check(!handler.post(() -> { throw new AssertionError("dead main"); }), "dead main rejects");
        throwsType(IllegalStateException.class, first::recycle);
        throwsType(IllegalStateException.class, Looper::loop);
        throwsType(IllegalStateException.class, Looper::prepare);
        check(Looper.getMainLooper() == looper, "main not reset");
        done("main owner, cross-thread enqueue, FIFO/front, callback/handle/async, delayed, safe drain");
    }

    private static void boundedRemovalAndWorker() {
        CountDownLatch entered = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        AtomicReference<Throwable> failure = new AtomicReference<>();
        HandlerThread thread = new HandlerThread("bounded-handler") {
            @Override protected void onLooperPrepared() {
                check(Looper.myLooper() == getLooper() && Looper.getMainLooper() != getLooper(),
                        "worker and main loops distinct");
                entered.countDown();
                await(release);
            }
        };
        check(thread.getLooper() == null && thread.getThreadId() == -1 && !thread.quit(), "unstarted worker");
        thread.setUncaughtExceptionHandler((t, e) -> failure.set(e));
        thread.start();
        try {
            await(entered);
            Looper owner = thread.getLooper();
            check(owner != null && owner.getThread() == thread, "actual HandlerThread owner");
            check(thread.getThreadId() > 0, "Linux kernel thread ID");
            Handler handler = new Handler(owner);
            Handler other = new Handler(owner);
            Object token1 = new String("same");
            Object token2 = new String("same");
            Runnable callback = () -> { throw new AssertionError("removed future callback"); };
            check(handler.postAtTime(callback, token1, Long.MAX_VALUE), "token 1");
            check(handler.postAtTime(callback, token2, Long.MAX_VALUE), "token 2");
            check(other.postAtTime(callback, token1, Long.MAX_VALUE), "other handler");
            check(handler.hasCallbacks(callback), "has callbacks");
            handler.removeCallbacks(callback, token1);
            check(handler.hasCallbacks(callback), "distinct equal token retained");
            handler.removeCallbacksAndMessages(token2);
            check(!handler.hasCallbacks(callback) && other.hasCallbacks(callback), "handler-specific identity removal");
            other.removeCallbacks(callback);
            check(!other.hasCallbacks(callback), "other remove callback");

            Message a = handler.obtainMessage(4, token1);
            Message b = handler.obtainMessage(4, token2);
            check(handler.sendMessageAtTime(a, Long.MAX_VALUE), "message a");
            check(handler.sendMessageAtTime(b, Long.MAX_VALUE), "message b");
            check(handler.hasMessages(4, token1), "has typed token");
            handler.removeMessages(4, token1);
            check(!handler.hasMessages(4, token1) && handler.hasMessages(4, token2), "message identity removal");
            handler.removeMessages(4);
            check(!handler.hasMessages(4) && owner.getQueue().isIdle(), "queue future idle after removal");
            throwsType(IllegalStateException.class, a::recycle);
            throwsType(IllegalArgumentException.class, () -> handler.sendMessageAtTime(new Message(), -1L));
            throwsType(UnsupportedOperationException.class, () ->
                    owner.getQueue().addOnFileDescriptorEventListener(new FileDescriptor(), 1, (fd, events) -> 0));
            throwsType(UnsupportedOperationException.class, () -> owner.getQueue().removeOnFileDescriptorEventListener(new FileDescriptor()));

            for (int i = 0; i < MessageQueue.MAX_PENDING; i++) {
                check(handler.postAtTime(callback, Long.MAX_VALUE), "bounded slot " + i);
            }
            check(!handler.postAtFrontOfQueue(callback), "full queue fails closed");
            handler.removeCallbacksAndMessages(null);
            check(!handler.hasCallbacks(callback), "all bounded callbacks removed");
            AtomicInteger real = new AtomicInteger();
            check(handler.post(() -> {
                check(Thread.currentThread() == thread && owner.isCurrentThread(), "HandlerThread actual worker");
                try {
                    int tid = Integer.parseInt(Files.readSymbolicLink(Paths.get("/proc/thread-self"))
                            .getFileName().toString());
                    check(tid == thread.getThreadId(), "actual native TID mismatch");
                } catch (Exception error) {
                    throw new AssertionError("could not independently read Linux TID", error);
                }
                real.incrementAndGet();
                check(thread.quitSafely(), "worker safe quit");
            }), "real worker callback");
            check(handler.postAtTime(callback, Long.MAX_VALUE), "future after actual worker post");
            release.countDown();
            join(thread);
            check(real.get() == 1 && failure.get() == null, "worker did not run exactly once");
            check(thread.getLooper() == null && thread.getThreadId() == -1 && !thread.quitSafely(),
                    "terminated worker is not reusable");
            check(!handler.post(callback), "dead worker rejects");
        } finally {
            release.countDown();
            thread.quit();
            join(thread);
        }
        throwsType(UnsupportedOperationException.class, () -> new HandlerThread("priority", 10));
        done("bounded queue, tokens/what/callback removals, actual worker/TID, unsupported scheduling");
    }

    private static void immediateQuitAndFailure() {
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        HandlerThread owner = new HandlerThread("quit-now");
        AtomicReference<Throwable> failure = new AtomicReference<>();
        owner.setUncaughtExceptionHandler((t, e) -> failure.set(e));
        owner.start();
        Handler h = new Handler(owner.getLooper());
        AtomicInteger runs = new AtomicInteger();
        check(h.post(() -> {
            runs.incrementAndGet();
            started.countDown();
            await(release);
        }), "running callback");
        try {
            await(started);
            check(h.post(() -> { runs.incrementAndGet(); }), "due queue");
            check(owner.quit(), "immediate stop from other thread");
            check(!h.post(runs::incrementAndGet), "closed queue rejects");
        } finally {
            release.countDown();
            join(owner);
        }
        check(runs.get() == 1 && failure.get() == null, "immediate quit discarded queued due work only");

        HandlerThread crashing = new HandlerThread("callback-failure");
        AtomicReference<Throwable> thrown = new AtomicReference<>();
        RuntimeException sentinel = new RuntimeException("exact callback error");
        CountDownLatch queued = new CountDownLatch(1);
        crashing.setUncaughtExceptionHandler((t, e) -> thrown.set(e));
        crashing.start();
        Handler die = new Handler(crashing.getLooper());
        AtomicInteger after = new AtomicInteger();
        check(die.post(() -> { await(queued); throw sentinel; }), "failing callback");
        check(die.post(after::incrementAndGet), "after-failure queued");
        queued.countDown();
        join(crashing);
        check(thrown.get() == sentinel && after.get() == 0 && !die.post(after::incrementAndGet),
                "callback exception propagated unchanged and queue failed closed");

        CountDownLatch prepared = new CountDownLatch(1);
        CountDownLatch failAllowed = new CountDownLatch(1);
        HandlerThread initFailure = new HandlerThread("prepare-failure") {
            @Override protected void onLooperPrepared() {
                prepared.countDown();
                await(failAllowed);
                throw sentinel;
            }
        };
        AtomicReference<Throwable> initError = new AtomicReference<>();
        initFailure.setUncaughtExceptionHandler((t, e) -> initError.set(e));
        initFailure.start();
        await(prepared);
        Handler duringPrepare = new Handler(initFailure.getLooper());
        check(duringPrepare.post(after::incrementAndGet), "queued during preparation");
        failAllowed.countDown();
        join(initFailure);
        check(initError.get() == sentinel && after.get() == 0 && !duringPrepare.post(after::incrementAndGet),
                "prepare callback failure tears down queue");
        done("immediate quit, uncaught dispatch exception, onLooperPrepared failure, teardown");
    }

    private static void idleAndInterrupt() {
        CountDownLatch idleOne = new CountDownLatch(1);
        CountDownLatch idleTwo = new CountDownLatch(1);
        AtomicInteger once = new AtomicInteger();
        AtomicInteger repeating = new AtomicInteger();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        HandlerThread thread = new HandlerThread("idle-owner") {
            @Override protected void onLooperPrepared() {
                Looper.myQueue().addIdleHandler(() -> {
                    check(Thread.currentThread() == this, "idle owner");
                    once.incrementAndGet();
                    return false;
                });
                Looper.myQueue().addIdleHandler(() -> {
                    check(Thread.currentThread() == this, "idle persistent owner");
                    if (repeating.incrementAndGet() == 1) idleOne.countDown();
                    else idleTwo.countDown();
                    return true;
                });
            }
        };
        thread.setUncaughtExceptionHandler((t, e) -> failure.set(e));
        thread.start();
        Handler handler = new Handler(thread.getLooper());
        await(idleOne);
        CountDownLatch real = new CountDownLatch(1);
        check(handler.post(real::countDown), "wake idle owner");
        await(real);
        await(idleTwo);
        thread.quit();
        join(thread);
        check(once.get() == 1 && repeating.get() == 2 && failure.get() == null,
                "idle handlers removed and not busy-spinning");

        CountDownLatch ready = new CountDownLatch(1);
        AtomicReference<Throwable> interrupted = new AtomicReference<>();
        AtomicReference<Boolean> interruptFlag = new AtomicReference<>();
        HandlerThread sleeper = new HandlerThread("interrupt-owner") {
            @Override protected void onLooperPrepared() {
                Looper.myQueue().addIdleHandler(() -> { ready.countDown(); return false; });
            }
        };
        sleeper.setUncaughtExceptionHandler((t, e) -> {
            interrupted.set(e); interruptFlag.set(t.isInterrupted());
        });
        sleeper.start();
        Handler sleeps = new Handler(sleeper.getLooper());
        await(ready);
        sleeper.interrupt();
        join(sleeper);
        check(interrupted.get() instanceof IllegalStateException
                && interrupted.get().getCause() instanceof InterruptedException
                && Boolean.TRUE.equals(interruptFlag.get()) && !sleeps.post(() -> {}),
                "interrupt aborts local wait with cause and status");
        done("owner idle handlers, stop/wake, wait interruption and closed queue");
    }

    private static void plainPrepareAndCopies() {
        CountDownLatch ready = new CountDownLatch(1);
        AtomicReference<Handler> handler = new AtomicReference<>();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        Thread thread = new Thread(() -> {
            Looper.prepare();
            throwsType(IllegalStateException.class, Looper::prepare);
            handler.set(new Handler());
            ready.countDown();
            Looper.loop();
        }, "plain-prepared-owner");
        thread.setUncaughtExceptionHandler((t, e) -> failure.set(e));
        thread.start();
        await(ready);
        Handler h = handler.get();
        CountDownLatch received = new CountDownLatch(1);
        check(h.post(() -> {
            check(Thread.currentThread() == thread && Looper.myLooper() == h.getLooper(), "plain owner");
            received.countDown();
            Looper.myLooper().quit();
        }), "plain owner work");
        await(received);
        join(thread);
        check(failure.get() == null, "plain Looper failure");
        Message original = Message.obtain(h, 101, 2, 3, "object");
        original.getData().putInt("count", 8);
        original.setAsynchronous(true);
        Message copied = Message.obtain(original);
        check(copied.what == 101 && copied.arg1 == 2 && copied.arg2 == 3 && copied.obj.equals("object")
                && copied.getTarget() == h && copied.isAsynchronous()
                && copied.getData().getInt("count") == 8, "obtain copy");
        copied.getData().putInt("count", 9);
        check(original.getData().getInt("count") == 8, "bundle copy independent");
        Message fresh = Message.obtain();
        fresh.copyFrom(original);
        check(fresh.getTarget() == null && fresh.what == 101 && fresh.getData().getInt("count") == 8,
                "copyFrom omits target");
        original.recycle();
        throwsType(IllegalStateException.class, original::recycle);
        throwsType(IllegalStateException.class, () -> Message.obtain(original));
        check(!h.sendMessage(fresh), "dead queue rejects copied message");
        throwsType(IllegalStateException.class, fresh::recycle);
        done("plain owner thread, message copies, recycle and dead queue");
    }

    private static void abandonedPlainOwner() {
        AtomicReference<Handler> reference = new AtomicReference<>();
        AtomicReference<Message> queued = new AtomicReference<>();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        AtomicInteger runs = new AtomicInteger();
        Runnable stranded = runs::incrementAndGet;
        RuntimeException sentinel = new RuntimeException("owner exits before loop");
        for (boolean throwBeforeLoop : new boolean[] {false, true}) {
            Thread abandoned = new Thread(() -> {
                Looper.prepare();
                Handler h = new Handler();
                Message message = Message.obtain(h, stranded);
                check(h.sendMessageAtTime(message, Long.MAX_VALUE), "live prepared owner accepts work");
                reference.set(h);
                queued.set(message);
                if (throwBeforeLoop) throw sentinel;
                // An ordinary prepared Java thread is allowed to return here.
            }, "abandoned-plain-owner");
            abandoned.setUncaughtExceptionHandler((t, e) -> failure.set(e));
            abandoned.start();
            join(abandoned);
            Handler h = reference.get();
            Message message = queued.get();
            check(h != null && message != null && !h.getLooper().getThread().isAlive(), "actual owner exited");
            check(h.getLooper().getQueue().isIdle() && !h.hasCallbacks(stranded), "stale queued work cleared");
            check(message.getTarget() == null && message.getCallback() == null, "stranded message released");
            throwsType(IllegalStateException.class, message::recycle);
            check(!h.post(stranded), "joined owner must reject enqueue");
            throwsType(IllegalStateException.class, () -> h.getLooper().getQueue().addIdleHandler(() -> true));
            check(runs.get() == 0, "abandoned work never dispatched");
            check(failure.get() == (throwBeforeLoop ? sentinel : null), "actual pre-loop exit/exception");
        }
        done("plain prepared owner exits before loop; stranded work and later posts fail closed");
    }

    public static void main(String[] args) {
        mainOwnerAndDispatch();
        boundedRemovalAndWorker();
        immediateQuitAndFailure();
        idleAndInterrupt();
        plainPrepareAndCopies();
        abandonedPlainOwner();
        long before = SystemClock.uptimeMillis();
        Thread.currentThread().interrupt();
        SystemClock.sleep(2L);
        check(Thread.interrupted() && SystemClock.uptimeMillis() >= before + 2L, "monotonic sleep restores interrupt");
        check(SystemClock.deadlineAfter(Long.MAX_VALUE) == Long.MAX_VALUE, "saturating delay");
        check(!SystemClock.setCurrentTimeMillis(0L), "host clock modification denied");
        check(passed == 6, "all groups executed");
        System.out.println("THREADING CONTRACT PASS groups=" + passed);
    }
}
