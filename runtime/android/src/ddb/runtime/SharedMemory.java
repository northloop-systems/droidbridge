package ddb.runtime;

import android.os.SystemClock;
import java.lang.ref.Cleaner;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;

/** Direct buffers that the app's ARM64 side can see too. */
public final class SharedMemory {
    private static final int SMALLEST = 6;
    private static final int LARGEST = 30;
    private static final int TRIES = 10;
    private static final long WAIT = 20;
    private static final Cleaner CLEANER = Cleaner.create();
    /** Places that are free again, by the power of two that is their size. */
    private static final List<Deque<Long>> FREE = new ArrayList<>();
    static {
        for (int i = 0; i <= LARGEST; i++) FREE.add(new ArrayDeque<>());
    }
    /** Nothing after this was ever used. */
    private static long end;

    private SharedMemory() { }

    /** The app's code calls this instead of the method of ByteBuffer. */
    public static ByteBuffer allocateDirect(int size) {
        if (size < 0) throw new IllegalArgumentException("capacity < 0: (" + size + " < 0)");
        if (!Calls.isUsed()) return ByteBuffer.allocateDirect(size);
        int power = Math.max(SMALLEST, 32 - Integer.numberOfLeadingZeros(Math.max(size, 1) - 1));
        long place = take(power);
        if (place < 0) {
            // Java only looks for buffers that nobody uses any more when it has a reason to.
            for (int i = 0; i < TRIES && place < 0; i++) {
                System.gc();
                SystemClock.sleep(WAIT);
                place = take(power);
            }
            if (place < 0) throw new OutOfMemoryError("no room for a direct buffer of " + size + " bytes");
        }
        ByteBuffer made = Calls.part(place, size);
        long found = place;
        CLEANER.register(made, () -> give(found, power));
        for (int at = 0; at + 8 <= size; at += 8) made.putLong(at, 0);
        for (int at = size & ~7; at < size; at++) made.put(at, (byte) 0);
        return made.order(ByteOrder.BIG_ENDIAN);
    }

    private static synchronized long take(int power) {
        if (power > LARGEST) return -1;
        Long again = FREE.get(power).poll();
        if (again != null) return again;
        if (end + (1L << power) > 1L << LARGEST) return -1;
        end += 1L << power;
        return end - (1L << power);
    }
    private static synchronized void give(long place, int power) { FREE.get(power).add(place); }
}
