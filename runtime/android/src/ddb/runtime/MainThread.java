package ddb.runtime;

import android.os.Looper;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.locks.LockSupport;

/**
 * Lends the main thread to the engine's own thread. The app's ARM64 code may only be
 * called from the main thread, but Unity calls it from a thread that it starts itself.
 * What that thread's Handlers get is run here instead, while it waits.
 */
public final class MainThread {
    /** Unity's name for its thread, which is all that tells it from the app's other threads. */
    static final String ENGINE = "UnityMain";
    /** 60 turns in a second: Unity asks for its next frame as soon as it has drawn one. */
    static final long TURN_NANOS = 16_666_667L;
    private static final long LONGEST_TURN_MILLIS = 60_000L;
    private static final long LONGEST_SILENCE_MILLIS = 30_000L;

    private static final BlockingQueue<FutureTask<Void>> TURNS = new ArrayBlockingQueue<>(1);

    private MainThread() { }

    /** If the main thread does what is posted to it while the app runs, and is not lent out. */
    public static boolean hasLoop() { return Calls.isUsed(); }

    /** If work of the current thread belongs on the main thread. */
    public static boolean isNeeded() {
        return !Calls.isUsed() && Thread.currentThread().getName().equals(ENGINE) && Looper.myLooper() != Looper.getMainLooper();
    }

    /** Has the main thread do this, and waits until it did. */
    public static void run(Runnable work) {
        run(work, LONGEST_TURN_MILLIS);
    }

    static void run(Runnable work, long longestMillis) {
        FutureTask<Void> turn = new FutureTask<>(work, null);
        if (!TURNS.offer(turn)) throw new IllegalStateException("the main thread is already lent out");
        try {
            turn.get(longestMillis, TimeUnit.MILLISECONDS);
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("interrupted while the main thread worked", stopped);
        } catch (ExecutionException failure) {
            throw new IllegalStateException(failure.getCause());
        } catch (TimeoutException late) {
            throw new IllegalStateException("the main thread did not finish in time", late);
        } finally {
            // Nobody waits for it any more.
            TURNS.remove(turn);
        }
    }

    /** Works for the engine's thread until that has had nothing to do for long. */
    public static void lend() {
        lend(LONGEST_SILENCE_MILLIS);
    }

    static void lend(long silenceMillis) {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper())
            throw new IllegalStateException("only the main thread can be lent out");
        if (Calls.isUsed()) {
            // Every thread can call the app, so this one only does its own work.
            Looper.ddbLoopOn();
            return;
        }
        try {
            long next = System.nanoTime();
            for (FutureTask<Void> turn; (turn = TURNS.poll(silenceMillis, TimeUnit.MILLISECONDS)) != null;) {
                turn.run();
                turn.get();
                // Turns that were missed during a slow one are not made up for.
                next = Math.max(next + TURN_NANOS, System.nanoTime());
                LockSupport.parkNanos(next - System.nanoTime());
            }
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("interrupted while the main thread was lent out", stopped);
        } catch (ExecutionException failure) {
            throw new IllegalStateException(failure.getCause());
        }
    }
}
