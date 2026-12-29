package android.os;

import java.util.Objects;

/**
 * In-process message ownership only. A send transfers ownership until dispatch
 * or cancellation. No Parcel, Messenger, Binder, remote UID or process IPC.
 * Objects are not pooled: a recycled message cannot be reused accidentally.
 */
public final class Message {
    public int what;
    public int arg1;
    public int arg2;
    public Object obj;
    public int sendingUid = -1;

    private Handler target;
    private Runnable callback;
    private Bundle data;
    private long when;
    private boolean asynchronous;
    private boolean inUse;
    private boolean recycled;

    public Message() { }
    public static Message obtain() { return new Message(); }

    public static Message obtain(Message original) {
        Objects.requireNonNull(original, "original");
        Message copy = new Message();
        synchronized (original) {
            if (original.recycled) throw new IllegalStateException("message recycled");
            copy.copyPayload(original);
            copy.target = original.target;
            copy.callback = original.callback;
        }
        return copy;
    }

    public static Message obtain(Handler handler) {
        Message result = obtain();
        result.target = handler;
        return result;
    }

    public static Message obtain(Handler handler, Runnable callback) {
        Message result = obtain(handler);
        result.callback = Objects.requireNonNull(callback, "callback");
        return result;
    }

    public static Message obtain(Handler handler, int what) {
        return obtain(handler, what, 0, 0, null);
    }

    public static Message obtain(Handler handler, int what, Object object) {
        return obtain(handler, what, 0, 0, object);
    }

    public static Message obtain(Handler handler, int what, int arg1, int arg2) {
        return obtain(handler, what, arg1, arg2, null);
    }

    public static Message obtain(Handler handler, int what, int arg1, int arg2, Object object) {
        Message result = obtain(handler);
        result.what = what;
        result.arg1 = arg1;
        result.arg2 = arg2;
        result.obj = object;
        return result;
    }

    public void copyFrom(Message original) {
        Objects.requireNonNull(original, "original");
        if (original == this) {
            synchronized (this) { requireFresh(); }
            return;
        }
        // Never hold two Message monitors at once.
        Message snapshot = obtain(original);
        synchronized (this) {
            requireFresh();
            copyPayload(snapshot);
        }
    }

    private void copyPayload(Message original) {
        what = original.what;
        arg1 = original.arg1;
        arg2 = original.arg2;
        obj = original.obj;
        sendingUid = original.sendingUid;
        asynchronous = original.asynchronous;
        data = original.data == null ? null : new Bundle(original.data);
    }

    public synchronized long getWhen() { return when; }

    public synchronized void setTarget(Handler handler) {
        requireFresh();
        target = handler;
    }

    public synchronized Handler getTarget() { return target; }
    public synchronized Runnable getCallback() { return callback; }

    public synchronized Bundle getData() {
        if (recycled) throw new IllegalStateException("message recycled");
        if (data == null) data = new Bundle();
        return data;
    }

    public synchronized Bundle peekData() { return data; }

    public synchronized void setData(Bundle value) {
        // A handler may update its data during dispatch, but not after recycle.
        if (recycled) throw new IllegalStateException("message recycled");
        data = value;
    }

    public void sendToTarget() {
        Handler handler = Objects.requireNonNull(getTarget(), "message target");
        handler.sendMessage(this);
    }

    public synchronized boolean isAsynchronous() { return asynchronous; }

    public synchronized void setAsynchronous(boolean value) {
        requireFresh();
        asynchronous = value;
    }

    public synchronized void recycle() {
        requireFresh();
        clear();
    }

    synchronized void claim(Handler handler, long uptime, boolean async) {
        requireFresh();
        target = Objects.requireNonNull(handler, "target");
        when = uptime;
        asynchronous |= async;
        inUse = true;
    }

    synchronized void release() {
        if (!inUse || recycled) throw new IllegalStateException("message not queued");
        clear();
    }

    private void requireFresh() {
        if (inUse || recycled) throw new IllegalStateException("message already sent or recycled");
    }

    private void clear() {
        inUse = false;
        recycled = true;
        target = null;
        callback = null;
        data = null;
        obj = null;
        what = 0;
        arg1 = 0;
        arg2 = 0;
        when = 0L;
        asynchronous = false;
        sendingUid = -1;
    }
}
