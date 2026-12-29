package ddb.testing;

import java.util.Objects;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;

/** What the tests of the Java classes check with. */
public final class Check {
    private static final long LONGEST_SECONDS = 10;

    private Check() { }

    public interface Action { void run() throws Exception; }

    public static void that(boolean condition, String what) {
        if (!condition) throw new AssertionError("not true: " + what);
    }

    public static void equal(Object expected, Object found) {
        if (!Objects.deepEquals(expected, found)) throw new AssertionError("expected " + show(expected) + ", found " + show(found));
    }
    private static String show(Object value) {
        return value instanceof Object[] array ? java.util.Arrays.deepToString(array)
                : value instanceof byte[] bytes ? java.util.Arrays.toString(bytes) : String.valueOf(value);
    }

    /** The message only has to contain the given one. */
    public static <T extends Throwable> T fails(Class<T> type, String message, Action action) {
        try {
            action.run();
        } catch (Throwable failure) {
            if (type.isInstance(failure) && String.valueOf(failure.getMessage()).contains(message)) return type.cast(failure);
            throw new AssertionError("expected " + type.getSimpleName() + " with \"" + message + "\", found " + failure, failure);
        }
        throw new AssertionError("expected " + type.getSimpleName() + " with \"" + message + "\", but it worked");
    }

    public static void await(CountDownLatch latch) {
        try {
            that(latch.await(LONGEST_SECONDS, TimeUnit.SECONDS), "it happened in time");
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            throw new AssertionError("interrupted", stopped);
        }
    }

    public static void await(BooleanSupplier condition, String what) {
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(LONGEST_SECONDS);
        while (!condition.getAsBoolean()) {
            that(System.nanoTime() < end, what);
            Thread.onSpinWait();
        }
    }

    public static void join(Thread thread) {
        try {
            thread.join(TimeUnit.SECONDS.toMillis(LONGEST_SECONDS));
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            throw new AssertionError("interrupted", stopped);
        }
        that(!thread.isAlive(), thread.getName() + " ended");
    }
}
