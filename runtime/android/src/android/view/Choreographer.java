package android.view;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Tells an app when to work on its next picture. Each thread with a Looper has one. */
public final class Choreographer {
    public interface FrameCallback {
        void doFrame(long frameTimeNanos);
    }

    private static final long FRAME_NANOS = 1_000_000_000L / 60;
    private static final long MILLI_NANOS = 1_000_000L;
    private static final ThreadLocal<Choreographer> LOCAL = ThreadLocal.withInitial(Choreographer::new);

    private static final class Wanted {
        final FrameCallback callback;
        final long from;

        Wanted(FrameCallback callback, long from) {
            this.callback = callback;
            this.from = from;
        }
    }

    private final Handler handler;
    private final List<Wanted> wanted = new ArrayList<>();
    private boolean waiting;
    private long last;

    private Choreographer() {
        if (Looper.myLooper() == null) throw new IllegalStateException("The current thread must have a looper!");
        handler = new Handler();
    }

    public static Choreographer getInstance() { return LOCAL.get(); }

    public void postFrameCallback(FrameCallback callback) { postFrameCallbackDelayed(callback, 0L); }
    public synchronized void postFrameCallbackDelayed(FrameCallback callback, long delayMillis) {
        wanted.add(new Wanted(Objects.requireNonNull(callback, "callback"), System.nanoTime() + delayMillis * MILLI_NANOS));
        prepareNext();
    }
    public synchronized void removeFrameCallback(FrameCallback callback) { wanted.removeIf(one -> one.callback == callback); }

    /** All frames are the same time apart, however long the work for one takes. */
    private void prepareNext() {
        if (waiting || wanted.isEmpty()) return;
        waiting = true;
        long now = System.nanoTime();
        long next = Math.max(last + FRAME_NANOS, now - (now - last) % FRAME_NANOS);
        handler.postAtTime(() -> work(next), SystemClock.uptimeMillis() + Math.max(0L, (next - now + MILLI_NANOS - 1) / MILLI_NANOS));
    }

    private void work(long time) {
        List<Wanted> now = new ArrayList<>();
        synchronized (this) {
            waiting = false;
            last = time;
            long until = Math.max(time + FRAME_NANOS, System.nanoTime());
            for (Wanted one : wanted) if (one.from - until <= 0) now.add(one);
            wanted.removeAll(now);
        }
        // What these ask for is for the next frame.
        for (Wanted one : now) one.callback.doFrame(time);
        synchronized (this) { prepareNext(); }
    }
}
