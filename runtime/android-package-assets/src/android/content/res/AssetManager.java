package android.content.res;

import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.util.Arrays;
import java.util.IdentityHashMap;
import java.util.Objects;

/**
 * Local stream access to the verified package namespace owned by a managed
 * process. Platform FD, XML parser, resource-map and URI APIs are not emulated.
 */
public final class AssetManager implements AutoCloseable {
    public static final int ACCESS_UNKNOWN = 0;
    public static final int ACCESS_RANDOM = 1;
    public static final int ACCESS_STREAMING = 2;
    public static final int ACCESS_BUFFER = 3;

    private static final int MAX_OPEN_FILES = 1024;
    private static final int MAX_PATH_CHARS = 4096;
    private static final int MAX_LIST_ENTRIES = 16384;
    private static final int MAX_LIST_CHARS = 1024 * 1024;

    // All broker and handle operations share this lock. A child never closes
    // the backend; manager teardown cannot race an in-flight range operation.
    private final Object lock = new Object();
    private final IdentityHashMap<AssetBackend.AssetFile, AssetStream> active = new IdentityHashMap<>();
    private AssetBackend backend;

    /** Internal host injection; this manager owns the backend until close. */
    public AssetManager(AssetBackend backend) {
        this.backend = Objects.requireNonNull(backend, "verified asset backend");
    }

    public InputStream open(String name) throws IOException {
        return open(name, ACCESS_STREAMING);
    }

    public InputStream open(String name, int accessMode) throws IOException {
        if (accessMode < ACCESS_UNKNOWN || accessMode > ACCESS_BUFFER)
            throw new IllegalArgumentException("unsupported asset access mode");
        checkPath(name, false);
        synchronized (lock) {
            requireOpen();
            if (active.size() >= MAX_OPEN_FILES) throw new IOException("asset handle limit reached");
            AssetBackend.AssetFile file;
            try { file = backend.open(name); }
            catch (RuntimeException error) { throw ioError("asset open failed", error); }
            if (file == null) throw new IOException("backend returned no asset handle");
            if (active.containsKey(file)) {
                // The already-owned handle is not closed or registered twice.
                throw new IOException("backend reused an active asset handle");
            }
            long length;
            try {
                length = file.length();
                if (length < 0L) throw new IOException("negative asset length");
            } catch (IOException | RuntimeException error) {
                IOException failure = ioError("invalid asset handle", error);
                try { file.close(); }
                catch (IOException | RuntimeException closeError) {
                    if (failure != closeError) failure.addSuppressed(closeError);
                }
                throw failure;
            }
            AssetStream stream = new AssetStream(file, length);
            active.put(file, stream);
            return stream;
        }
    }

    public String[] list(String path) throws IOException {
        checkPath(path, true);
        synchronized (lock) {
            requireOpen();
            String[] entries;
            try { entries = backend.list(path); }
            catch (RuntimeException error) { throw ioError("asset list failed", error); }
            if (entries == null || entries.length > MAX_LIST_ENTRIES)
                throw new IOException("invalid or oversized asset directory listing");
            String[] result = entries.clone();
            int chars = 0;
            for (String child : result) {
                if (child == null || child.indexOf('/') >= 0)
                    throw new IOException("backend returned an invalid immediate child");
                checkPath(child, false);
                if (child.length() > MAX_LIST_CHARS - chars)
                    throw new IOException("asset directory listing exceeds bound");
                chars += child.length();
            }
            Arrays.sort(result);
            for (int i = 1; i < result.length; i++) {
                if (result[i - 1].equals(result[i]))
                    throw new IOException("backend returned duplicate asset directory key");
            }
            return result;
        }
    }

    /** Trusted host observation; does not create a new asset capability. */
    public boolean ddbIsOpen() {
        synchronized (lock) { return backend != null; }
    }

    /** End DDB's managed application asset lifetime, including open children. */
    @Override public void close() {
        synchronized (lock) {
            AssetBackend closing = backend;
            if (closing == null) return;
            backend = null;
            IOException failure = null;
            while (!active.isEmpty()) {
                AssetStream stream = active.values().iterator().next();
                try { stream.closeLocked(); }
                catch (IOException | RuntimeException error) {
                    failure = accumulate(failure, ioError("asset stream close failed", error));
                }
            }
            try { closing.close(); }
            catch (IOException | RuntimeException error) {
                failure = accumulate(failure, ioError("asset backend close failed", error));
            }
            if (failure != null) throw new UncheckedIOException("asset manager teardown failed", failure);
        }
    }

    private void requireOpen() throws IOException {
        if (backend == null) throw new IOException("asset manager closed");
    }

    /**
     * Preserve exact spelling/Unicode; never decode URI escaping or normalize
     * traversal. The broker receives only normalized relative ZIP keys.
     */
    private static void checkPath(String path, boolean allowRoot) throws IOException {
        Objects.requireNonNull(path, "asset path");
        if (path.isEmpty() && allowRoot) return;
        if (path.isEmpty() || path.length() > MAX_PATH_CHARS)
            throw new FileNotFoundException("invalid relative asset path");
        int segment = 0;
        for (int i = 0; i < path.length(); i++) {
            char c = path.charAt(i);
            if (c == '/' ) {
                checkSegment(path, segment, i);
                segment = i + 1;
            } else if (c == '\\' || c == ':' || Character.isISOControl(c)) {
                throw new FileNotFoundException("invalid relative asset path");
            } else if (Character.isHighSurrogate(c)) {
                if (++i >= path.length() || !Character.isLowSurrogate(path.charAt(i)))
                    throw new FileNotFoundException("invalid relative asset Unicode");
            } else if (Character.isLowSurrogate(c)) {
                throw new FileNotFoundException("invalid relative asset Unicode");
            }
        }
        checkSegment(path, segment, path.length());
    }

    private static void checkSegment(String path, int start, int end) throws IOException {
        int n = end - start;
        if (n == 0 || (n == 1 && path.charAt(start) == '.')
                || (n == 2 && path.charAt(start) == '.' && path.charAt(start + 1) == '.'))
            throw new FileNotFoundException("invalid relative asset path segment");
    }

    private static IOException ioError(String context, Exception cause) {
        return cause instanceof IOException ? (IOException) cause : new IOException(context, cause);
    }

    private static IOException accumulate(IOException previous, IOException next) {
        if (previous == null) return next;
        if (previous != next) previous.addSuppressed(next);
        return previous;
    }

    private final class AssetStream extends InputStream {
        private AssetBackend.AssetFile file;
        private final long length;
        private long cursor;
        private long mark;
        private final byte[] single = new byte[1];

        AssetStream(AssetBackend.AssetFile file, long length) {
            this.file = file;
            this.length = length;
        }

        @Override public int read() throws IOException {
            synchronized (lock) {
                int count = read(single, 0, 1);
                return count < 0 ? -1 : single[0] & 0xff;
            }
        }

        @Override public int read(byte[] destination, int off, int len) throws IOException {
            Objects.requireNonNull(destination, "destination");
            if (off < 0 || len < 0 || off > destination.length - len)
                throw new IndexOutOfBoundsException("asset destination slice");
            synchronized (lock) {
                requireStreamOpen();
                if (len == 0) return 0;
                if (cursor == length) return -1;
                int request = (int) Math.min(Math.min((long) len, length - cursor), AssetBackend.MAX_READ_BYTES);
                try {
                    int count = file.readAt(cursor, destination, off, request);
                    if (count <= 0 || count > request)
                        throw new IOException("backend read count contradicts bounded asset length");
                    cursor += count;
                    return count;
                } catch (IOException | RuntimeException error) {
                    IOException failure = ioError("asset range read failed", error);
                    // Do not resume a stream with an untrusted short/failed range.
                    try { closeLocked(); }
                    catch (IOException | RuntimeException closeError) {
                        if (failure != closeError) failure.addSuppressed(closeError);
                    }
                    throw failure;
                }
            }
        }

        @Override public long skip(long count) throws IOException {
            synchronized (lock) {
                requireStreamOpen();
                if (count <= 0L) return 0L;
                long skipped = Math.min(count, length - cursor);
                cursor += skipped;
                return skipped;
            }
        }

        @Override public int available() throws IOException {
            synchronized (lock) {
                requireStreamOpen();
                return (int) Math.min(length - cursor, Integer.MAX_VALUE);
            }
        }

        @Override public boolean markSupported() { return true; }

        @Override public void mark(int readLimit) {
            if (readLimit < 0) throw new IllegalArgumentException("negative asset mark limit");
            synchronized (lock) {
                if (file == null) throw new IllegalStateException("asset stream closed");
                // Seekable read-at makes buffering unnecessary, even past readLimit.
                mark = cursor;
            }
        }

        @Override public void reset() throws IOException {
            synchronized (lock) {
                requireStreamOpen();
                cursor = mark;
            }
        }

        @Override public void close() throws IOException {
            synchronized (lock) { closeLocked(); }
        }

        void closeLocked() throws IOException {
            AssetBackend.AssetFile closing = file;
            if (closing == null) return;
            file = null;
            active.remove(closing);
            try { closing.close(); }
            catch (RuntimeException error) { throw ioError("asset handle close failed", error); }
        }

        private void requireStreamOpen() throws IOException {
            if (file == null) throw new IOException("asset stream closed");
        }
    }
}
