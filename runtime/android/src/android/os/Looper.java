package android.os;

import java.util.function.BooleanSupplier;

/** One prepared local Looper per Java thread; main binding is process-once. */
public final class Looper {
    private static final ThreadLocal<Looper> LOCAL = new ThreadLocal<>();
    private static volatile Looper main;

    private final Thread owner;
    private final MessageQueue queue;
    private boolean loopStarted;

    private Looper(boolean applicationMayQuit) {
        owner = Thread.currentThread();
        queue = new MessageQueue(owner, applicationMayQuit);
    }

    public static void prepare() { prepareLocal(true); }

    private static Looper prepareLocal(boolean applicationMayQuit) {
        if (LOCAL.get() != null) throw new IllegalStateException("only one Looper per thread");
        Looper looper = new Looper(applicationMayQuit);
        LOCAL.set(looper);
        return looper;
    }

    public static void prepareMainLooper() { bindMain(); }

    /**
     * Host-runtime bootstrap, before application callbacks. Only the first
     * process binding obtains a shutdown capability; no public getter exposes
     * it to an app with ordinary getMainLooper(). A new managed process needs
     * a new host JVM, not a mutable main-thread reset.
     */
    public static RuntimeMain prepareMainLooperForRuntime() {
        return new RuntimeMain(bindMain());
    }

    private static synchronized Looper bindMain() {
        if (main != null) throw new IllegalStateException("main Looper already prepared");
        Looper looper = prepareLocal(false);
        main = looper;
        return looper;
    }

    public static final class RuntimeMain {
        private final Looper looper;
        private RuntimeMain(Looper looper) { this.looper = looper; }
        public void quit() { looper.queue.requestQuit(false); }
        public void quitSafely() { looper.queue.requestQuit(true); }
    }

    public static Looper myLooper() { return LOCAL.get(); }
    public static Looper getMainLooper() { return main; }
    public static MessageQueue myQueue() { return requirePrepared().queue; }

    private static Looper requirePrepared() {
        Looper result = LOCAL.get();
        if (result == null) throw new IllegalStateException("Looper.prepare() required");
        return result;
    }

    public static void loop() {
        Looper looper = requirePrepared();
        if (!looper.isCurrentThread() || looper.loopStarted)
            throw new IllegalStateException("Looper may only start once on its owner");
        looper.loopStarted = true;
        try {
            looper.work(() -> false);
        } finally {
            // Uncaught app callback exceptions propagate unchanged. The queue
            // becomes dead and never silently accepts work after a failed loop.
            looper.queue.terminate();
        }
    }

    /** For something that runs in the loop and lasts until its end. */
    public static void ddbLoopOn() { requirePrepared().work(() -> false); }
    /** Or until this is so. */
    public static void ddbLoopUntil(BooleanSupplier done) { requirePrepared().work(done); }

    private void work(BooleanSupplier done) {
        for (Message message; !done.getAsBoolean() && (message = queue.next()) != null;) {
            try {
                message.getTarget().dispatchMessage(message);
            } finally {
                message.release();
            }
        }
    }

    public Thread getThread() { return owner; }
    public MessageQueue getQueue() { return queue; }
    public boolean isCurrentThread() { return Thread.currentThread() == owner; }
    public void quit() { queue.quitFromApplication(false); }
    public void quitSafely() { queue.quitFromApplication(true); }

    // HandlerThread may fail in onLooperPrepared before entering loop().
    void terminateOnOwnerExit() {
        if (!isCurrentThread()) throw new IllegalStateException("Looper owner mismatch");
        queue.terminate();
    }
}
