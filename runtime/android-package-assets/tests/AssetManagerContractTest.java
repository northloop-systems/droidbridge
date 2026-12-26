package ddb.assets;

import android.content.res.AssetManager;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** Actual production Java stream access against authored local range handles. */
public final class AssetManagerContractTest {
    private static int groups;

    @FunctionalInterface private interface Checked { void run() throws Exception; }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static Throwable throwsType(Class<? extends Throwable> type, Checked action) {
        try {
            action.run();
        } catch (Throwable error) {
            check(type.isInstance(error), "expected " + type + ", got " + error);
            return error;
        }
        throw new AssertionError("expected " + type);
    }

    private static void await(CountDownLatch latch) {
        try { check(latch.await(5, TimeUnit.SECONDS), "latch deadline"); }
        catch (InterruptedException failure) {
            Thread.currentThread().interrupt();
            throw new AssertionError(failure);
        }
    }

    private static void join(Thread t) {
        try { t.join(5000L); }
        catch (InterruptedException failure) {
            Thread.currentThread().interrupt();
            throw new AssertionError(failure);
        }
        check(!t.isAlive(), "thread still alive: " + t.getName());
    }

    private static void done(String message) {
        groups++;
        System.out.println("PASS " + message);
    }

    private static int value(long offset) {
        return (int) ((offset * 31L + 217L) & 0xffL);
    }

    // Virtual authored bytes (including >8GiB logical size) are generated on
    // demand. No giant test arrays, file path, URI, ZIP/APK or network access.
    private static final class Backend implements AssetBackend {
        final Map<String, Long> entries = new HashMap<>();
        final Map<String, String[]> directories = new HashMap<>();
        final AtomicInteger currentReads = new AtomicInteger();
        int largestRequest;
        int opens;
        int lists;
        int reads;
        int fileCloses;
        int backendCloses;
        long lastOffset;
        boolean closed;
        boolean forceReadError;
        boolean forceLengthError;
        boolean forceFileCloseError;
        boolean forceBackendCloseError;
        int invalidReadCount = Integer.MIN_VALUE;
        boolean nullOpen;
        boolean aliasOpen;
        File recent;
        CountDownLatch readEntered;
        CountDownLatch readRelease;

        Backend() {
            entries.put("nested/data.bin", 17L);
            entries.put("nested/empty.bin", 0L);
            entries.put("huge", (1L << 33) + 29L);
            entries.put("literal/%2e%2e", 1L);
            entries.put("unicode/\uD83D\uDE00", 2L);
            entries.put("negative", -1L);
            directories.put("", new String[] {"unicode", "nested", "literal", "huge", "empty"});
            directories.put("nested", new String[] {"empty.bin", "data.bin"});
            directories.put("empty", new String[0]);
        }

        @Override public AssetFile open(String name) throws IOException {
            check(!closed, "backend open after close");
            opens++;
            if (nullOpen) return null;
            if (aliasOpen && recent != null && !recent.closed) return recent;
            Long length = entries.get(name);
            if (length == null) throw new FileNotFoundException(name);
            recent = new File(length);
            return recent;
        }

        @Override public String[] list(String path) throws IOException {
            check(!closed, "backend list after close");
            lists++;
            String[] entries = directories.get(path);
            if (entries == null) throw new FileNotFoundException(path);
            return entries; // deliberately mutable; manager must isolate its result.
        }

        @Override public void close() throws IOException {
            check(!closed, "backend closed twice");
            closed = true;
            backendCloses++;
            if (forceBackendCloseError) throw new IOException("backend close sentinel");
        }

        private final class File implements AssetFile {
            final long length;
            boolean closed;
            File(long length) { this.length = length; }

            @Override public long length() throws IOException {
                check(!closed, "length after close");
                if (forceLengthError) throw new IOException("length sentinel");
                return length;
            }

            @Override public int readAt(long offset, byte[] dst, int off, int len) throws IOException {
                check(!closed && !Backend.this.closed, "range read after close");
                check(currentReads.incrementAndGet() == 1, "backend operations collided");
                try {
                    check(offset >= 0L && offset < length, "readAt before start or after EOF");
                    check(len > 0 && len <= MAX_READ_BYTES, "oversized or zero backend range");
                    check(off >= 0 && off <= dst.length - len && len <= length - offset, "invalid destination/range");
                    reads++;
                    lastOffset = offset;
                    largestRequest = Math.max(largestRequest, len);
                    if (readEntered != null) {
                        readEntered.countDown();
                        await(readRelease);
                    }
                    if (forceReadError) throw new IOException("range sentinel");
                    if (invalidReadCount != Integer.MIN_VALUE) return invalidReadCount;
                    // Simulate a short broker range at a 4096-byte page edge.
                    int count = Math.min(len, 4096 - (int) (offset % 4096L));
                    for (int i = 0; i < count; i++) dst[off + i] = (byte) value(offset + i);
                    return count;
                } finally {
                    currentReads.decrementAndGet();
                }
            }

            @Override public void close() throws IOException {
                check(!closed, "file closed twice");
                closed = true;
                fileCloses++;
                if (forceFileCloseError) throw new IOException("file close sentinel");
            }
        }
    }

    private static void pathAndListing() throws Exception {
        Backend backend = new Backend();
        try (AssetManager manager = new AssetManager(backend)) {
            check(Arrays.equals(manager.list(""), new String[] {"empty", "huge", "literal", "nested", "unicode"}),
                    "root sorted exact immediate entries");
            String[] listed = manager.list("nested");
            check(Arrays.equals(listed, new String[] {"data.bin", "empty.bin"}), "nested assets");
            listed[0] = "changed";
            check(manager.list("nested")[0].equals("data.bin"), "backend response not aliased");
            check(manager.list("empty").length == 0, "existing empty directory");
            throwsType(FileNotFoundException.class, () -> manager.list("missing"));
            throwsType(FileNotFoundException.class, () -> manager.list("huge"));
            throwsType(FileNotFoundException.class, () -> manager.open("missing"));
            throwsType(FileNotFoundException.class, () -> manager.open("nested"));
            int opens = backend.opens;
            int lists = backend.lists;
            String[] invalid = {"/a", "a/", "a//b", "a/./b", "a/../b", ".", "..",
                    "a\\b", "http://example.invalid/a", "C:/a", "a:b", "a\u0000b", "a\u007fb",
                    new String(new char[] {0xd800}), new String(new char[] {0xdc00})};
            for (String name : invalid) {
                throwsType(FileNotFoundException.class, () -> manager.open(name));
                throwsType(FileNotFoundException.class, () -> manager.list(name));
            }
            throwsType(FileNotFoundException.class, () -> manager.open(""));
            throwsType(NullPointerException.class, () -> manager.open(null));
            throwsType(IllegalArgumentException.class, () -> manager.open("huge", -1));
            throwsType(IllegalArgumentException.class, () -> manager.open("huge", 4));
            check(backend.opens == opens && backend.lists == lists, "invalid paths/modes never reached backend");
            try (InputStream literal = manager.open("literal/%2e%2e");
                 InputStream unicode = manager.open("unicode/\uD83D\uDE00")) {
                check(literal.read() == value(0) && unicode.read() == value(0), "exact literal Unicode keys");
            }
            backend.directories.put("bad", new String[] {"one", "one"});
            throwsType(IOException.class, () -> manager.list("bad"));
            backend.directories.put("bad", new String[] {"nested/child"});
            throwsType(IOException.class, () -> manager.list("bad"));
            backend.directories.put("bad", new String[] {".."});
            throwsType(IOException.class, () -> manager.list("bad"));
            backend.directories.put("bad", new String[] {null});
            throwsType(IOException.class, () -> manager.list("bad"));
            backend.directories.put("bad", new String[16385]);
            throwsType(IOException.class, () -> manager.list("bad"));
        }
        check(backend.backendCloses == 1, "path manager closed");
        done("normalized path rejection before backend, exact root/nested/empty list, duplicate/invalid list fail closed");
    }

    private static void streamCursorAndHugeRanges() throws Exception {
        Backend backend = new Backend();
        try (AssetManager manager = new AssetManager(backend);
             InputStream a = manager.open("nested/data.bin", AssetManager.ACCESS_RANDOM);
             InputStream b = manager.open("nested/data.bin", AssetManager.ACCESS_UNKNOWN);
             InputStream empty = manager.open("nested/empty.bin");
             InputStream huge = manager.open("huge", AssetManager.ACCESS_BUFFER)) {
            check(a.markSupported() && a.available() == 17 && b.available() == 17, "independent cursors");
            check(a.read() == value(0) && b.read() == value(0), "unsigned first byte each handle");
            byte[] slice = new byte[10];
            Arrays.fill(slice, (byte) 99);
            check(a.read(slice, 2, 4) == 4, "exact short slice");
            for (int i = 0; i < 4; i++) check((slice[i + 2] & 0xff) == value(i + 1), "slice byte");
            check(slice[0] == 99 && slice[1] == 99 && slice[6] == 99 && slice[9] == 99,
                    "unchanged destination offset guards");
            check(a.available() == 12 && b.available() == 16, "independent cursor movement");
            a.mark(1);
            check(a.skip(7) == 7 && a.read() == value(12), "skip as logical offset");
            a.reset();
            check(a.read() == value(5), "seekable reset despite readlimit");
            check(a.skip(Long.MAX_VALUE) == 11 && a.available() == 0, "skip overflow clamp");
            int reads = backend.reads;
            check(a.read(slice, 3, 0) == 0 && a.read() == -1 && a.read(slice, 0, 1) == -1,
                    "zero-length and EOF semantics");
            check(empty.available() == 0 && empty.read() == -1 && empty.read(slice, 0, 0) == 0,
                    "empty file");
            check(backend.reads == reads, "no backend read for zero or EOF");
            throwsType(IndexOutOfBoundsException.class, () -> b.read(slice, -1, 1));
            throwsType(IndexOutOfBoundsException.class, () -> b.read(slice, 0, -1));
            throwsType(IndexOutOfBoundsException.class, () -> b.read(slice, Integer.MAX_VALUE, 3));
            throwsType(IndexOutOfBoundsException.class, () -> b.read(slice, 0, Integer.MAX_VALUE));
            throwsType(NullPointerException.class, () -> b.read(null, 0, 0));
            check(b.skip(-5) == 0 && b.read() == value(1), "negative skip");
            b.reset();
            check(b.read() == value(0), "initial mark is beginning");

            check(huge.available() == Integer.MAX_VALUE, "long asset availability saturated");
            byte[] range = new byte[200000];
            int n = huge.read(range, 20, 180000);
            check(n == 4096 && backend.largestRequest == AssetBackend.MAX_READ_BYTES, "bounded request and short page read");
            for (int i = 0; i < n; i++) check((range[20 + i] & 0xff) == value(i), "range byte " + i);
            check(huge.skip((1L << 32) + 7L) == (1L << 32) + 7L, "seek past 32-bit boundary");
            long cursor = 4096L + (1L << 32) + 7L;
            huge.mark(0);
            check(huge.read() == value(cursor) && backend.lastOffset == cursor, "64-bit broker offset");
            huge.reset();
            check(huge.read() == value(cursor), "large mark reset exact");
            check(huge.skip(Long.MAX_VALUE) == ((1L << 33) + 29L) - cursor - 1L, "large EOF clamp");
            check(huge.read() == -1, "huge EOF");
            throwsType(IllegalArgumentException.class, () -> huge.mark(-1));
            // Explicit ACCESS_BUFFER still uses ranges and never materializes the asset.
        }
        check(backend.fileCloses == 4 && backend.backendCloses == 1, "all streams/backend closed once");
        done("independent actual streams, byte/slice, skip/mark/reset, EOF/zero, >8GiB virtual length and 128KiB ranges");
    }

    private static void faultAndTeardown() throws Exception {
        Backend backend = new Backend();
        AssetManager manager = new AssetManager(backend);
        throwsType(IOException.class, () -> manager.open("negative"));
        check(backend.fileCloses == 1, "invalid length released file");
        backend.forceLengthError = true;
        backend.forceFileCloseError = true;
        Throwable sizeFault = throwsType(IOException.class, () -> manager.open("huge"));
        check(sizeFault.getMessage().contains("length sentinel") && sizeFault.getSuppressed().length == 1,
                "length and cleanup failure surfaced");
        backend.forceLengthError = false;
        backend.forceFileCloseError = false;
        backend.nullOpen = true;
        throwsType(IOException.class, () -> manager.open("huge"));
        backend.nullOpen = false;

        InputStream independent = manager.open("huge");
        backend.aliasOpen = true;
        throwsType(IOException.class, () -> manager.open("huge"));
        check(independent.read() == value(0), "aliased handle refusal did not close existing stream");
        backend.aliasOpen = false;

        int[] malformed = {0, -1, 2}; // before EOF for a one-byte request
        for (int count : malformed) {
            InputStream bad = manager.open("huge");
            int prior = backend.fileCloses;
            backend.invalidReadCount = count;
            throwsType(IOException.class, bad::read);
            check(backend.fileCloses == prior + 1, "invalid broker count closes handle");
            throwsType(IOException.class, bad::read);
            bad.close();
            check(backend.fileCloses == prior + 1, "fault close idempotent");
            backend.invalidReadCount = Integer.MIN_VALUE;
        }
        InputStream bad = manager.open("huge");
        backend.forceReadError = true;
        backend.forceFileCloseError = true;
        Throwable readFault = throwsType(IOException.class, bad::read);
        check(readFault.getMessage().contains("range sentinel") && readFault.getSuppressed().length == 1,
                "range and close failure surfaced");
        backend.forceReadError = false;
        backend.forceFileCloseError = false;
        InputStream a = manager.open("huge");
        InputStream b = manager.open("huge");
        int prior = backend.fileCloses;
        backend.forceFileCloseError = true;
        backend.forceBackendCloseError = true;
        Throwable closing = throwsType(UncheckedIOException.class, manager::close);
        check(closing.getCause() instanceof IOException && closing.getCause().getSuppressed().length == 3,
                "all three file and one backend close failures reported");
        check(backend.fileCloses == prior + 3 && backend.backendCloses == 1, "every child and backend closed once");
        for (InputStream child : new InputStream[] {independent, a, b}) {
            throwsType(IOException.class, child::read);
            throwsType(IOException.class, () -> child.skip(1));
            throwsType(IOException.class, child::available);
            throwsType(IOException.class, child::reset);
            throwsType(IllegalStateException.class, () -> child.mark(0));
            child.close();
        }
        throwsType(IOException.class, () -> manager.open("huge"));
        throwsType(IOException.class, () -> manager.list(""));
        manager.close();
        check(backend.fileCloses == prior + 3 && backend.backendCloses == 1, "manager close idempotent after failure");
        done("invalid/aliased handles, invalid/failed range counts, fail-closed child and manager teardown");
    }

    private static void boundedHandles() throws Exception {
        Backend backend = new Backend();
        AssetManager manager = new AssetManager(backend);
        InputStream[] open = new InputStream[1024];
        for (int i = 0; i < open.length; i++) open[i] = manager.open("huge");
        throwsType(IOException.class, () -> manager.open("huge"));
        check(backend.opens == 1024, "limit enforced before opening backend");
        open[0].close();
        InputStream last = manager.open("huge");
        check(last.read() == value(0), "capacity reclaimed");
        manager.close();
        for (InputStream item : open) item.close();
        last.close();
        check(backend.fileCloses == 1025 && backend.backendCloses == 1, "open handle limit not leaked");
        done("hard open-handle bound and reclaim without leaking handles");
    }

    private static void crossedThreadsAndClose() throws Exception {
        Backend backend = new Backend();
        AssetManager manager = new AssetManager(backend);
        InputStream first = manager.open("huge");
        InputStream second = manager.open("huge");
        backend.readEntered = new CountDownLatch(1);
        backend.readRelease = new CountDownLatch(1);
        AtomicReference<Throwable> workerError = new AtomicReference<>();
        AtomicInteger got = new AtomicInteger(-1);
        CountDownLatch closing = new CountDownLatch(1);
        CountDownLatch closed = new CountDownLatch(1);
        Thread reader = new Thread(() -> {
            try { got.set(first.read()); }
            catch (Throwable error) { workerError.set(error); }
        }, "actual-range-reader");
        Thread closer = new Thread(() -> {
            try { closing.countDown(); manager.close(); }
            catch (Throwable error) { workerError.set(error); }
            finally { closed.countDown(); }
        }, "actual-manager-teardown");
        reader.start();
        try {
            await(backend.readEntered);
            closer.start();
            await(closing);
            check(closed.getCount() == 1, "close must wait for in-flight read");
        } finally {
            backend.readRelease.countDown();
            join(reader);
            join(closer);
        }
        check(workerError.get() == null && got.get() == value(0) && closed.getCount() == 0,
                "in-flight range completed then teardown");
        check(backend.fileCloses == 2 && backend.backendCloses == 1 && backend.currentReads.get() == 0,
                "teardown released all handles");
        throwsType(IOException.class, first::read);
        throwsType(IOException.class, second::read);
        done("actual cross-thread read versus exact-once synchronized lifetime close");
    }

    public static void main(String[] args) throws Exception {
        pathAndListing();
        streamCursorAndHugeRanges();
        faultAndTeardown();
        boundedHandles();
        crossedThreadsAndClose();
        check(groups == 5, "all groups completed");
        System.out.println("ASSET STREAM CONTRACT PASS groups=" + groups);
    }
}
