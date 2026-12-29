package ddb.runtime;

import android.os.Handler;
import android.os.Looper;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicReference;

final class MainThreadTest {
    /** Runs this as Unity's thread, and gives what it threw. */
    private static AtomicReference<Throwable> engine(Runnable work, Thread[] started) {
        AtomicReference<Throwable> failure = new AtomicReference<>();
        started[0] = new Thread(work, MainThread.ENGINE);
        started[0].setUncaughtExceptionHandler((thread, thrown) -> failure.set(thrown));
        started[0].start();
        return failure;
    }

    static void theEnginesHandlersRunOnTheMainThread() {
        Looper.prepareMainLooperForRuntime();
        Thread main = Thread.currentThread();
        List<Thread> ran = new ArrayList<>();
        Thread[] engine = {null};
        AtomicReference<Throwable> failure = engine(() -> {
            Looper.prepare();
            Handler handler = new Handler();
            for (int i = 0; i < 10; i++) handler.post(() -> ran.add(Thread.currentThread()));
            handler.post(() -> Looper.getMainLooper());
            handler.post(() -> { });
            Check.that(MainThread.isNeeded(), "the engine needs the main thread");
            new Handler(Looper.myLooper()).postDelayed(engine[0]::interrupt, 1000);
            Looper.loop();
        }, engine);
        long before = System.nanoTime();
        MainThread.lend(300);
        Check.equal(java.util.Collections.nCopies(10, main), ran);
        Check.that(System.nanoTime() - before >= 10 * MainThread.TURN_NANOS, "not more than 60 turns in a second");
        Check.that(!MainThread.isNeeded(), "the main thread needs no other");
        MainThread.lend(1000);
        Check.join(engine[0]);
        Check.that(failure.get() instanceof IllegalStateException, "the interrupt ended it");
    }

    static void otherThreadsKeepTheirWork() throws Exception {
        Looper.prepareMainLooperForRuntime();
        Thread[] ran = {null};
        Thread other = new Thread(() -> {
            Looper.prepare();
            new Handler().post(() -> {
                ran[0] = Thread.currentThread();
                Looper.myLooper().quit();
            });
            Looper.loop();
        }, "other");
        other.start();
        Check.join(other);
        Check.equal(other, ran[0]);
    }

    static void aFailureEndsBothSides() {
        Looper.prepareMainLooperForRuntime();
        RuntimeException reason = new RuntimeException("reason");
        Thread[] engine = {null};
        AtomicReference<Throwable> failure = engine(() -> MainThread.run(() -> { throw reason; }), engine);
        Check.equal(reason, Check.fails(IllegalStateException.class, "reason", () -> MainThread.lend(5000)).getCause());
        Check.join(engine[0]);
        Check.equal(reason, failure.get().getCause());
    }

    static void doesNotWaitForever() {
        for (int i = 0; i < 2; i++)
            Check.fails(IllegalStateException.class, "did not finish in time", () -> MainThread.run(() -> { }, 20));
    }

    static void onlyOneCanWait() {
        CountDownLatch started = new CountDownLatch(1);
        Looper.prepareMainLooperForRuntime();
        Thread[] engine = {null};
        AtomicReference<Throwable> failure = engine(() -> {
            started.countDown();
            MainThread.run(() -> { });
        }, engine);
        Check.await(started);
        Check.await(() -> engine[0].getState() == Thread.State.TIMED_WAITING, "the engine waits");
        Check.fails(IllegalStateException.class, "already lent out", () -> MainThread.run(() -> { }));
        engine[0].interrupt();
        Check.join(engine[0]);
        Check.that(failure.get().getMessage().contains("interrupted while the main thread worked"), "interrupted: " + failure.get());
    }

    static void onlyTheMainThreadCanBeLent() {
        Check.fails(IllegalStateException.class, "only the main thread", () -> MainThread.lend());
        Looper.prepare();
        Check.fails(IllegalStateException.class, "only the main thread", () -> MainThread.lend());
    }

    static void anInterruptEndsIt() {
        Looper.prepareMainLooperForRuntime();
        Thread.currentThread().interrupt();
        Check.fails(IllegalStateException.class, "interrupted while the main thread was lent out", () -> MainThread.lend());
        Check.that(Thread.interrupted(), "the interrupt is kept");
    }
}
