package android.view;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;

/** Looper-owned software frame timer. No display, GPU, or hardware vsync is implied. */
public final class Choreographer {
    public interface FrameCallback { void doFrame(long frameTimeNanos); }

    private static final ThreadLocal<Choreographer> LOCAL = new ThreadLocal<>();
    private static final long INTERVAL_NANOS = 16_666_667L;
    private static final long MAX_DELAY_MILLIS = 86_400_000L;
    private final Handler handler;
    private final long originNanos;
    private final long originUptime;
    // Only the bound Looper dispatches or updates this relative tick.
    private long lastDeliveredTick;

    private Choreographer(Looper owner) {
        handler = Handler.createAsync(owner);
        originNanos = System.nanoTime();
        // Round up so scheduling on the millisecond queue cannot precede the
        // nominal frame timestamp. This is not hardware display time.
        originUptime = SystemClock.uptimeMillis() + 1L;
    }

    public static Choreographer getInstance() {
        Looper owner = Looper.myLooper();
        if (owner == null) throw new IllegalStateException("Choreographer requires a prepared Looper");
        Choreographer result = LOCAL.get();
        if (result == null) {
            result = new Choreographer(owner);
            LOCAL.set(result);
        }
        return result;
    }

    public void postFrameCallback(FrameCallback callback) { postFrameCallbackDelayed(callback, 0L); }

    public void postFrameCallbackDelayed(FrameCallback callback, long delayMillis) {
        if (callback == null) throw new IllegalArgumentException("callback must not be null");
        if (delayMillis > MAX_DELAY_MILLIS) throw new IllegalArgumentException("software frame delay exceeds one day");
        long elapsed = Math.max(0L, System.nanoTime() - originNanos);
        long eligible = Math.addExact(elapsed, Math.max(0L, delayMillis) * 1_000_000L);
        long tick = Math.multiplyExact(eligible / INTERVAL_NANOS + 1L, INTERVAL_NANOS);
        enqueueFrameAtTick(callback, tick);
    }

    private void enqueueFrameAtTick(FrameCallback callback, long tick) {
        long deadline = Math.addExact(originUptime, tick / 1_000_000L + (tick % 1_000_000L == 0L ? 0L : 1L));
        // The queue owns each callback and its token, with no private pending
        // collection that could survive Looper termination. Same-deadline
        // posts run in queue order. Reposts always target a future timer tick.
        if (!handler.postAtTime(() -> dispatchFrame(callback, tick), callback, deadline)) {
            throw new IllegalStateException("software frame callback queue closed or full");
        }
    }

    private void dispatchFrame(FrameCallback callback, long tick) {
        // A cross-thread producer can be delayed between sampling and queueing;
        // its old deadline may arrive after a newer tick has already dispatched.
        // Keep the time base monotonic on the owner, preserving equal-tick times.
        lastDeliveredTick = Math.max(lastDeliveredTick, tick);
        callback.doFrame(originNanos + lastDeliveredTick);
    }

    public void removeFrameCallback(FrameCallback callback) {
        if (callback == null) throw new IllegalArgumentException("callback must not be null");
        handler.removeCallbacksAndMessages(callback);
    }
}
