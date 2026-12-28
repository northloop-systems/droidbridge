package ddb.runtime;

import android.content.Context;
import android.content.SharedPreferences;
import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import java.util.concurrent.*;

import static java.nio.file.LinkOption.NOFOLLOW_LINKS;

/** One managed process. The parent of the data root is supplied by the trusted host. */
final class AppStorage implements AutoCloseable {
    private final Path root;
    private final String packageName;
    private final Map<String, Preferences> preferences = new HashMap<>();
    private final ExecutorService writes = Executors.newSingleThreadExecutor();
    private final Set<Closeable> streams = ConcurrentHashMap.newKeySet();
    private volatile boolean closed;

    AppStorage(String packageName) {
        this.packageName = leaf(packageName);
        root = Paths.get(System.getProperty("ddb.dataRoot",
                System.getProperty("user.home") + "/.droidbridge")).toAbsolutePath().normalize();
    }

    private static String leaf(String name) {
        if (name.isEmpty() || name.equals(".") || name.equals("..") || name.contains("/")
                || name.contains("\\") || name.indexOf(0) >= 0)
            throw new IllegalArgumentException("expected a single file name");
        return name;
    }

    private static void check(Path path, boolean directory) throws IOException {
        PosixFileAttributes a = Files.readAttributes(path, PosixFileAttributes.class, NOFOLLOW_LINKS);
        String permissions = directory ? "rwx------" : "rw-------";
        if (!(directory ? a.isDirectory() : a.isRegularFile())
                || !a.permissions().equals(PosixFilePermissions.fromString(permissions))
                || !a.owner().equals(Files.getOwner(Paths.get("/proc/self")))
                || (!directory && !Integer.valueOf(1).equals(Files.getAttribute(path, "unix:nlink", NOFOLLOW_LINKS))))
            throw new AccessDeniedException(path.toString());
    }

    private static Path directory(Path path) throws IOException {
        try {
            Files.createDirectory(path, PosixFilePermissions.asFileAttribute(
                    PosixFilePermissions.fromString("rwx------")));
        } catch (FileAlreadyExistsException exists) {
            // Validate existing entries without repairing or following them.
        }
        check(path, true);
        return path;
    }

    private Path dir(String kind) throws IOException {
        if (root.getParent() == null || !root.getParent().toRealPath().equals(root.getParent()))
            throw new AccessDeniedException(root.toString());
        return directory(directory(directory(root).resolve(packageName)).resolve(kind));
    }

    void active() {
        if (closed) throw new IllegalStateException("managed storage closed");
    }

    private File location(String kind) {
        active();
        try { return dir(kind).toFile(); }
        catch (IOException e) { throw new UncheckedIOException(e); }
    }

    File getFilesDir() { return location("files"); }
    File getCacheDir() { return location("cache"); }

    private static FileNotFoundException failure(IOException e) {
        FileNotFoundException error = new FileNotFoundException(e.getMessage());
        error.initCause(e);
        return error;
    }

    synchronized FileInputStream openFileInput(String name) throws FileNotFoundException {
        active();
        leaf(name);
        try {
            Path path = dir("files").resolve(name);
            check(path, false);
            FileInputStream input = new FileInputStream(path.toFile()) {
                @Override public void close() throws IOException {
                    try { super.close(); }
                    finally { streams.remove(this); }
                }
            };
            streams.add(input);
            return input;
        } catch (IOException e) { throw failure(e); }
    }

    synchronized FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException {
        active();
        if (mode != 0 && mode != Context.MODE_APPEND) throw new SecurityException("unsupported file mode");
        try {
            AtomicOutput stream = output("files", leaf(name), mode == Context.MODE_APPEND);
            streams.add(stream);
            return stream;
        }
        catch (IOException e) { throw failure(e); }
    }

    private static boolean existing(Path path) throws IOException {
        try { check(path, false); return true; }
        catch (NoSuchFileException missing) { return false; }
    }

    private AtomicOutput output(String kind, String name, boolean append) throws IOException {
        Path target = dir(kind).resolve(name);
        boolean copy = existing(target) && append;
        // Pin the parent for rename and rollback, even if it is moved while the stream is open.
        DirectoryStream<Path> parent = Files.newDirectoryStream(target.getParent());
        if (!(parent instanceof SecureDirectoryStream)) {
            parent.close();
            throw new IOException("storage requires directory-relative operations");
        }
        SecureDirectoryStream<Path> pinned = (SecureDirectoryStream<Path>) parent;
        Path temp = null;
        AtomicOutput stream;
        try {
            temp = Files.createTempFile(target.getParent(), ".ddb-", ".tmp",
                    PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
            stream = new AtomicOutput(temp, target, kind, pinned);
        } catch (IOException e) {
            try {
                if (temp != null) pinned.deleteFile(temp.getFileName());
            } finally { pinned.close(); }
            throw e;
        }
        if (copy) {
            try { Files.copy(target, stream); }
            catch (IOException e) {
                stream.failed = true;
                stream.close();
                throw e;
            }
        }
        return stream;
    }

    private final class AtomicOutput extends FileOutputStream {
        final Path temp, target;
        final String kind;
        final SecureDirectoryStream<Path> parent;
        boolean failed, done;

        AtomicOutput(Path temp, Path target, String kind, SecureDirectoryStream<Path> parent) throws IOException {
            super(temp.toFile());
            this.temp = temp;
            this.target = target;
            this.kind = kind;
            this.parent = parent;
        }

        @Override public void write(int b) throws IOException {
            try { super.write(b); } catch (IOException e) { failed = true; throw e; }
        }
        @Override public void write(byte[] bytes) throws IOException { write(bytes, 0, bytes.length); }
        @Override public void write(byte[] bytes, int offset, int length) throws IOException {
            try { super.write(bytes, offset, length); } catch (IOException e) { failed = true; throw e; }
        }

        @Override public synchronized void close() throws IOException {
            if (done) return;
            done = true;
            boolean published = false;
            try {
                try { if (!failed) getFD().sync(); }
                finally { super.close(); }
                if (failed) return;
                if (closed && kind.equals("files")) throw new IOException("managed storage closed");
                dir(kind);
                check(temp, false);
                existing(target);
                Object original = parent.getFileAttributeView(BasicFileAttributeView.class).readAttributes().fileKey();
                if (!original.equals(Files.readAttributes(target.getParent(), BasicFileAttributes.class, NOFOLLOW_LINKS).fileKey()))
                    throw new IOException("storage directory replaced");
                parent.move(temp.getFileName(), parent, target.getFileName());
                published = true;
            } finally {
                streams.remove(this);
                try { if (!published) parent.deleteFile(temp.getFileName()); }
                finally { parent.close(); }
            }
        }
    }

    synchronized SharedPreferences getSharedPreferences(String name, int mode) {
        active();
        if (mode != 0) throw new SecurityException("unsupported preferences mode");
        return preferences.computeIfAbsent(leaf(name), key -> new Preferences(this, key));
    }

    Map<String, Object> read(String name) {
        try {
            Path path = dir("shared_prefs").resolve(name);
            if (!existing(path)) return new HashMap<>();
            try (DataInputStream in = new DataInputStream(new BufferedInputStream(Files.newInputStream(path)))) {
                return PreferenceCodec.read(in);
            }
        } catch (IOException e) { throw new UncheckedIOException(e); }
    }

    Future<Boolean> save(String name, Map<String, Object> snapshot) {
        return writes.submit(() -> {
            try (AtomicOutput file = output("shared_prefs", name, false)) {
                try {
                    DataOutputStream out = new DataOutputStream(new BufferedOutputStream(file));
                    PreferenceCodec.write(out, snapshot);
                    out.flush();
                } catch (IOException | RuntimeException e) {
                    file.failed = true;
                    throw e;
                }
                return true;
            } catch (IOException e) {
                System.err.println("SharedPreferences write failed: " + e);
                return false;
            }
        });
    }

    @Override public synchronized void close() {
        closed = true;
        IOException failure = null;
        for (Closeable stream : streams) {
            try {
                if (stream instanceof AtomicOutput) ((AtomicOutput) stream).failed = true;
                stream.close();
            } catch (IOException e) { failure = e; }
        }
        writes.shutdown();
        boolean interrupted = false;
        while (!writes.isTerminated()) {
            try { writes.awaitTermination(Long.MAX_VALUE, TimeUnit.NANOSECONDS); }
            catch (InterruptedException e) { interrupted = true; }
        }
        if (interrupted) Thread.currentThread().interrupt();
        if (failure != null) throw new UncheckedIOException(failure);
    }
}
