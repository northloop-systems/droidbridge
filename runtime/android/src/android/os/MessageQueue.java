package android.os;

import java.io.FileDescriptor;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;
import java.util.PriorityQueue;
import java.util.function.Predicate;

/** Bounded ordered, synchronized, in-process queue; only owner may dequeue. */
public final class MessageQueue {
    public interface IdleHandler { boolean queueIdle(); }
    public interface OnFileDescriptorEventListener {
        int EVENT_INPUT = 1;
        int EVENT_OUTPUT = 2;
        int EVENT_ERROR = 4;
        int onFileDescriptorEvents(FileDescriptor descriptor, int events);
    }

    static final int MAX_PENDING = 4096;
    private static final int MAX_IDLE = 64;
    private enum State { OPEN, SAFE_DRAIN, IMMEDIATE, TERMINATED }

    private static final class Pending implements Comparable<Pending> {
        final Message message;
        final long when;
        final long sequence;
        Pending(Message message, long when, long sequence) {
            this.message = message;
            this.when = when;
            this.sequence = sequence;
        }
        @Override public int compareTo(Pending other) {
            // Android time zero inserts at the front, newest front entry first.
            int order = Long.compare(when, other.when);
            if (order != 0) return order;
            return when == 0L ? Long.compare(other.sequence, sequence) : Long.compare(sequence, other.sequence);
        }
    }

    private final Thread owner;
    private final boolean applicationMayQuit;
    private final PriorityQueue<Pending> pending = new PriorityQueue<>();
    private final List<IdleHandler> idleHandlers = new ArrayList<>();
    private State state = State.OPEN;
    private long sequence;

    MessageQueue(Thread owner, boolean applicationMayQuit) {
        this.owner = owner;
        this.applicationMayQuit = applicationMayQuit;
    }

    synchronized boolean enqueue(Handler target, Message message, long uptime, boolean async) {
        if (uptime < 0L) throw new IllegalArgumentException("negative absolute uptime");
        terminateIfOwnerDead();
        message.claim(target, uptime, async);
        if (state != State.OPEN || pending.size() >= MAX_PENDING || sequence == Long.MAX_VALUE) {
            message.release();
            return false;
        }
        pending.add(new Pending(message, uptime, sequence++));
        notifyAll();
        return true;
    }

    Message next() {
        requireOwner();
        boolean idleNotified = false;
        for (;;) {
            List<IdleHandler> idle = null;
            synchronized (this) {
                if (state == State.IMMEDIATE || state == State.TERMINATED) return null;
                Pending head = pending.peek();
                long now = SystemClock.uptimeMillis();
                if (head != null && head.when <= now) return pending.remove().message;
                if (state == State.SAFE_DRAIN) return null;
                if (!idleNotified && !idleHandlers.isEmpty()) {
                    idleNotified = true;
                    idle = new ArrayList<>(idleHandlers);
                } else {
                    // A bounded wait avoids converting extreme valid times to an
                    // overflowing timeout. Any new enqueue/removal/quit wakes it.
                    long waitMillis = head == null ? 0L : Math.min(head.when - now, 60000L);
                    try { wait(waitMillis); }
                    catch (InterruptedException exception) {
                        Thread.currentThread().interrupt();
                        throw new IllegalStateException("Looper owner interrupted while waiting", exception);
                    }
                }
            }
            if (idle != null) {
                for (IdleHandler handler : idle) {
                    synchronized (this) {
                        if (state != State.OPEN) break;
                    }
                    // Invoke on owner, without holding the queue lock. Unlike
                    // Android's process logger, an uncaught error is fail-closed.
                    if (!handler.queueIdle()) removeIdleHandler(handler);
                }
            }
        }
    }

    synchronized void remove(Handler target, Predicate<Message> test) {
        terminateIfOwnerDead();
        for (Iterator<Pending> iter = pending.iterator(); iter.hasNext();) {
            Pending item = iter.next();
            if (item.message.getTarget() == target && test.test(item.message)) {
                iter.remove();
                item.message.release();
            }
        }
        notifyAll();
    }

    synchronized boolean has(Handler target, Predicate<Message> test) {
        terminateIfOwnerDead();
        for (Pending item : pending) {
            if (item.message.getTarget() == target && test.test(item.message)) return true;
        }
        return false;
    }

    public synchronized boolean isIdle() {
        terminateIfOwnerDead();
        Pending head = pending.peek();
        return head == null || head.when > SystemClock.uptimeMillis();
    }

    public synchronized void addIdleHandler(IdleHandler handler) {
        Objects.requireNonNull(handler, "idle handler");
        terminateIfOwnerDead();
        if (state != State.OPEN || idleHandlers.size() >= MAX_IDLE)
            throw new IllegalStateException("idle handler queue closed or full");
        idleHandlers.add(handler);
        notifyAll();
    }

    public synchronized void removeIdleHandler(IdleHandler handler) {
        terminateIfOwnerDead();
        for (Iterator<IdleHandler> iter = idleHandlers.iterator(); iter.hasNext();) {
            if (iter.next() == handler) {
                iter.remove();
                break;
            }
        }
    }

    public void addOnFileDescriptorEventListener(FileDescriptor descriptor, int events,
                                                  OnFileDescriptorEventListener listener) {
        throw new UnsupportedOperationException("native file descriptor polling is not implemented");
    }

    public void removeOnFileDescriptorEventListener(FileDescriptor descriptor) {
        throw new UnsupportedOperationException("native file descriptor polling is not implemented");
    }

    synchronized void quitFromApplication(boolean safely) {
        if (!applicationMayQuit) throw new IllegalStateException("main Looper may not be quit by application");
        requestQuit(safely);
    }

    synchronized void requestQuit(boolean safely) {
        terminateIfOwnerDead();
        // Android's first quit request owns the disposition of queued work.
        if (state != State.OPEN) return;
        if (safely) {
            state = State.SAFE_DRAIN;
            final long cutoff = SystemClock.uptimeMillis();
            for (Iterator<Pending> iter = pending.iterator(); iter.hasNext();) {
                Pending item = iter.next();
                if (item.when > cutoff) {
                    iter.remove();
                    item.message.release();
                }
            }
        } else {
            state = State.IMMEDIATE;
            discardAll();
        }
        idleHandlers.clear();
        notifyAll();
    }

    synchronized void terminate() {
        state = State.TERMINATED;
        discardAll();
        idleHandlers.clear();
        notifyAll();
    }

    // An arbitrary Java owner can prepare and exit without entering loop().
    // Observe real Thread liveness on external operations, release stranded
    // messages, and never accept work for a joined/dead owner. No watchdog or
    // invented lifecycle; an enqueue concurrent with exit may have won first.
    private void terminateIfOwnerDead() {
        if (state != State.TERMINATED && !owner.isAlive()) terminate();
    }

    private void discardAll() {
        Pending item;
        while ((item = pending.poll()) != null) item.message.release();
    }

    private void requireOwner() {
        if (Thread.currentThread() != owner)
            throw new IllegalStateException("only Looper owner may dequeue messages");
    }
}
