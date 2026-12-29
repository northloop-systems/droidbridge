package android.os;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Paths;

/** Real Java worker thread with its own prepared Looper and controlled exit. */
public class HandlerThread extends Thread {
    private Looper looper;
    private boolean finished;
    private volatile int threadId = -1;

    public HandlerThread(String name) { this(name, 0); }

    public HandlerThread(String name, int priority) {
        // Linux shares out the processors, as for the other threads (see Process).
        super(name);
    }

    protected void onLooperPrepared() { }

    @Override public void run() {
        if (Thread.currentThread() != this)
            throw new IllegalStateException("HandlerThread must be started as a Java thread");
        Looper.prepare();
        Looper owned = Looper.myLooper();
        threadId = nativeThreadId();
        synchronized (this) {
            looper = owned;
            notifyAll();
        }
        try {
            onLooperPrepared();
            Looper.loop();
        } finally {
            owned.terminateOnOwnerExit();
            synchronized (this) {
                looper = null;
                finished = true;
                threadId = -1;
                notifyAll();
            }
        }
    }

    public Looper getLooper() {
        boolean interrupted = false;
        try {
            synchronized (this) {
                while (!finished && isAlive() && looper == null) {
                    try { wait(); }
                    catch (InterruptedException exception) { interrupted = true; }
                }
                return !finished && isAlive() ? looper : null;
            }
        } finally {
            if (interrupted) Thread.currentThread().interrupt();
        }
    }

    public boolean quit() {
        Looper current = getLooper();
        if (current == null) return false;
        current.quit();
        return true;
    }

    public boolean quitSafely() {
        Looper current = getLooper();
        if (current == null) return false;
        current.quitSafely();
        return true;
    }

    public int getThreadId() {
        if (threadId == -1 && isAlive() && getLooper() != null && threadId == -1)
            throw new UnsupportedOperationException("Linux native thread ID unavailable");
        return threadId;
    }

    private static int nativeThreadId() {
        try {
            // Linux exposes the calling thread's actual kernel TID here.
            int id = Integer.parseInt(Files.readSymbolicLink(Paths.get("/proc/thread-self"))
                    .getFileName().toString());
            return id > 0 ? id : -1;
        } catch (IOException | NumberFormatException | SecurityException exception) {
            return -1;
        }
    }
}
