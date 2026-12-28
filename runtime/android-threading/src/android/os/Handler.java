package android.os;

import java.util.Objects;

/** Dispatches in-process callbacks and messages only on the bound Looper. */
public class Handler {
    public interface Callback {
        boolean handleMessage(Message message);
    }

    private final Looper looper;
    private final Callback callback;
    private final boolean asynchronous;

    public Handler() { this(requirePrepared(), null, false); }
    public Handler(Callback callback) { this(requirePrepared(), callback, false); }
    public Handler(Looper looper) { this(looper, null, false); }
    public Handler(Looper looper, Callback callback) { this(looper, callback, false); }

    private Handler(Looper looper, Callback callback, boolean async) {
        this.looper = Objects.requireNonNull(looper, "looper");
        this.callback = callback;
        asynchronous = async;
    }

    private static Looper requirePrepared() {
        Looper looper = Looper.myLooper();
        if (looper == null) throw new IllegalStateException("Handler requires Looper.prepare()");
        return looper;
    }

    public static Handler createAsync(Looper looper) { return new Handler(looper, null, true); }
    public static Handler createAsync(Looper looper, Callback callback) {
        return new Handler(looper, Objects.requireNonNull(callback, "callback"), true);
    }

    public void handleMessage(Message message) { }

    private static final java.util.concurrent.ArrayBlockingQueue<java.util.concurrent.FutureTask<Void>> surfaceCalls =
            new java.util.concurrent.ArrayBlockingQueue<>(1);
    /** A viewer window is attached, so the session has no frame limit. */
    private static final boolean LIVE = Boolean.getBoolean("ddb.live");
    private static int logged;
    public static void probeSurface() {
        if (Looper.myLooper() != Looper.getMainLooper()) throw new IllegalStateException();
        try {
            java.util.concurrent.FutureTask<Void> task = surfaceCalls.poll(2, java.util.concurrent.TimeUnit.SECONDS);
            if (task == null) throw new IllegalStateException("No surface task");
            System.err.println("Probe: dispatching surface on owner");
            task.run();
            task.get();
            System.err.println("Probe: surface task returned");
            long next = System.nanoTime();
            for (int i=0; LIVE || i<900; i++) {
                if (LIVE) {
                    // Pace frames at 60 Hz without catching up after a stall.
                    long now = System.nanoTime();
                    if (next > now) java.util.concurrent.locks.LockSupport.parkNanos(next - now);
                    next = Math.max(next, now) + 16_666_667L;
                } else if (i >= 10) Thread.sleep(20);
                task = surfaceCalls.poll(LIVE ? 30_000 : 500, java.util.concurrent.TimeUnit.MILLISECONDS);
                if (task == null) break;
                task.run();
                task.get();
                if (!LIVE || i < 100) System.err.println("Probe: Unity task returned " + i);
            }
        } catch (Exception e) { throw new IllegalStateException(e); }
    }
    public void dispatchMessage(Message message) {
        Runnable action = message.getCallback();
        if (Thread.currentThread().getName().equals("UnityMain")
                && Looper.myLooper() != Looper.getMainLooper()) {
            if (!LIVE || logged++ < 100) System.err.println("Probe: UnityMain " + getMessageName(message) + " " + message.obj);
            java.util.concurrent.FutureTask<Void> task = new java.util.concurrent.FutureTask<>(() -> dispatchMessage(message), null);
            surfaceCalls.add(task);
            try { task.get(60, java.util.concurrent.TimeUnit.SECONDS); }
            catch (Exception e) { throw new IllegalStateException(e); }
            return;
        }
        if (action != null) action.run();
        else if (callback == null || !callback.handleMessage(message)) handleMessage(message);
    }

    public String getMessageName(Message message) {
        Runnable action = message.getCallback();
        return action == null ? "0x" + Integer.toHexString(message.what) : action.getClass().getName();
    }

    public final Message obtainMessage() { return Message.obtain(this); }
    public final Message obtainMessage(int what) { return Message.obtain(this, what); }
    public final Message obtainMessage(int what, Object object) { return Message.obtain(this, what, object); }
    public final Message obtainMessage(int what, int arg1, int arg2) {
        return Message.obtain(this, what, arg1, arg2);
    }
    public final Message obtainMessage(int what, int arg1, int arg2, Object object) {
        return Message.obtain(this, what, arg1, arg2, object);
    }

    public final boolean post(Runnable action) { return postDelayed(action, 0L); }
    public final boolean postAtTime(Runnable action, long uptime) {
        return postAtTime(action, null, uptime);
    }
    public final boolean postAtTime(Runnable action, Object token, long uptime) {
        Message message = Message.obtain(this, action);
        message.obj = token;
        return sendMessageAtTime(message, uptime);
    }
    public final boolean postDelayed(Runnable action, long delay) {
        return postDelayed(action, null, delay);
    }
    public final boolean postDelayed(Runnable action, Object token, long delay) {
        return postAtTime(action, token, SystemClock.deadlineAfter(delay));
    }
    public final boolean postAtFrontOfQueue(Runnable action) {
        return sendMessageAtFrontOfQueue(Message.obtain(this, action));
    }

    public final boolean sendMessage(Message message) { return sendMessageDelayed(message, 0L); }
    public final boolean sendEmptyMessage(int what) { return sendMessage(obtainMessage(what)); }
    public final boolean sendEmptyMessageDelayed(int what, long delay) {
        return sendMessageDelayed(obtainMessage(what), delay);
    }
    public final boolean sendEmptyMessageAtTime(int what, long uptime) {
        return sendMessageAtTime(obtainMessage(what), uptime);
    }
    public final boolean sendMessageDelayed(Message message, long delay) {
        return sendMessageAtTime(message, SystemClock.deadlineAfter(delay));
    }
    public boolean sendMessageAtTime(Message message, long uptime) {
        return looper.getQueue().enqueue(this, Objects.requireNonNull(message, "message"), uptime, asynchronous);
    }
    public final boolean sendMessageAtFrontOfQueue(Message message) {
        return looper.getQueue().enqueue(this, Objects.requireNonNull(message, "message"), 0L, asynchronous);
    }

    public final void removeCallbacks(Runnable action) { removeCallbacks(action, null); }
    public final void removeCallbacks(Runnable action, Object token) {
        if (action != null) looper.getQueue().remove(this, m -> m.getCallback() == action && matchToken(m, token));
    }
    public final void removeMessages(int what) { removeMessages(what, null); }
    public final void removeMessages(int what, Object object) {
        looper.getQueue().remove(this, m -> m.what == what && matchToken(m, object));
    }
    public final void removeCallbacksAndMessages(Object token) {
        looper.getQueue().remove(this, m -> matchToken(m, token));
    }
    public final boolean hasMessages(int what) { return hasMessages(what, null); }
    public final boolean hasMessages(int what, Object object) {
        return looper.getQueue().has(this, m -> m.what == what && matchToken(m, object));
    }
    public final boolean hasCallbacks(Runnable action) {
        return action != null && looper.getQueue().has(this, m -> m.getCallback() == action);
    }

    private static boolean matchToken(Message message, Object token) {
        return token == null || message.obj == token;
    }

    public final Looper getLooper() { return looper; }
}
