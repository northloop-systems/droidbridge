package android.os;

/**
 * Monotonic managed-process time, not Android device boot time. The same clock
 * drives all message scheduling. Host wall clock changes cannot move it.
 */
public final class SystemClock {
    private static final long ORIGIN = System.nanoTime();
    private SystemClock() { }

    public static long uptimeNanos() {
        // Reserve absolute time zero for Handler's front-of-queue operation.
        long elapsed = Math.max(0L, System.nanoTime() - ORIGIN);
        return elapsed > Long.MAX_VALUE - 1000000L ? Long.MAX_VALUE : elapsed + 1000000L;
    }

    public static long uptimeMillis() { return uptimeNanos() / 1000000L; }

    // A local host process has no separate Android device-suspend clock.
    public static long elapsedRealtime() { return uptimeMillis(); }
    public static long elapsedRealtimeNanos() { return uptimeNanos(); }

    public static void sleep(long millis) {
        if (millis <= 0L) return;
        long end = deadlineAfter(millis);
        boolean interrupted = false;
        try {
            for (;;) {
                long left = end - uptimeMillis();
                if (left <= 0L) return;
                try { Thread.sleep(Math.min(left, 60000L)); }
                catch (InterruptedException exception) { interrupted = true; }
            }
        } finally {
            if (interrupted) Thread.currentThread().interrupt();
        }
    }

    static long deadlineAfter(long delay) {
        long now = uptimeMillis();
        long positive = Math.max(0L, delay);
        return positive > Long.MAX_VALUE - now ? Long.MAX_VALUE : now + positive;
    }

    // Deliberately do not change the host clock.
    public static boolean setCurrentTimeMillis(long ignored) { return false; }
}
