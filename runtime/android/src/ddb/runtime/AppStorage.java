package ddb.runtime;

import android.content.Context;
import android.content.SharedPreferences;
import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.AccessDeniedException;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.attribute.PosixFileAttributes;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

import static java.nio.file.LinkOption.NOFOLLOW_LINKS;

/**
 * The app's own files, in the folder that the launcher keeps for it. Nothing in there is
 * followed or trusted that is not a plain file or folder of this user alone.
 */
final class AppStorage implements AutoCloseable {
    static final String FILES = "files";
    static final String CACHE = "cache";
    static final String PREFERENCES = "shared_prefs";
    static final FileAttribute<Set<PosixFilePermission>> PRIVATE_FILE = only("rw-------");
    private static final FileAttribute<Set<PosixFilePermission>> PRIVATE_FOLDER = only("rwx------");
    private static final String ROOT_PROPERTY = "ddb.dataRoot";

    private final Path root;
    private final String packageName;
    private final Map<String, Preferences> preferences = new HashMap<>();
    private final ExecutorService writer = Executors.newSingleThreadExecutor();
    private final Set<Closeable> streams = ConcurrentHashMap.newKeySet();
    private volatile boolean closed;

    AppStorage(String packageName) {
        this.packageName = plainName(packageName);
        root = root();
    }

    /** The folder that has one for each app. */
    static Path root() {
        return Paths.get(System.getProperty(ROOT_PROPERTY, System.getProperty("user.home") + "/.droidbridge")).toAbsolutePath().normalize();
    }

    private static FileAttribute<Set<PosixFilePermission>> only(String permissions) {
        return PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString(permissions));
    }

    private static String plainName(String name) {
        if (name.isEmpty() || name.equals(".") || name.equals("..") || name.contains("/") || name.contains("\\") || name.indexOf(0) >= 0)
            throw new IllegalArgumentException("not the name of a file: " + name);
        return name;
    }

    File getFilesDir() { return publicFolder(FILES); }
    File getCacheDir() { return publicFolder(CACHE); }
    private File publicFolder(String kind) {
        requireOpen();
        try {
            return folder(kind).toFile();
        } catch (IOException failure) {
            throw new UncheckedIOException(failure);
        }
    }

    synchronized FileInputStream openFileInput(String name) throws FileNotFoundException {
        requireOpen();
        plainName(name);
        try {
            Path path = folder(FILES).resolve(name);
            check(path, PRIVATE_FILE);
            FileInputStream input = new FileInputStream(path.toFile()) {
                @Override public void close() throws IOException {
                    try {
                        super.close();
                    } finally {
                        streams.remove(this);
                    }
                }
            };
            streams.add(input);
            return input;
        } catch (IOException failure) {
            throw notFound(failure);
        }
    }

    /** What is written only replaces the file once the stream is closed. */
    synchronized FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException {
        requireOpen();
        if (mode != Context.MODE_PRIVATE && mode != Context.MODE_APPEND) throw new SecurityException("file mode " + mode);
        plainName(name);
        try {
            AtomicOutput output = new AtomicOutput(this, FILES, name);
            streams.add(output);
            if (mode == Context.MODE_APPEND) output.copyOld();
            return output;
        } catch (IOException failure) {
            throw notFound(failure);
        }
    }

    synchronized SharedPreferences getSharedPreferences(String name, int mode) {
        requireOpen();
        if (mode != Context.MODE_PRIVATE) throw new SecurityException("preferences mode " + mode);
        return preferences.computeIfAbsent(plainName(name), key -> new Preferences(this, key));
    }

    private static FileNotFoundException notFound(IOException failure) {
        FileNotFoundException error = new FileNotFoundException(failure.getMessage());
        error.initCause(failure);
        return error;
    }

    void requireOpen() {
        if (closed) throw new IllegalStateException("the app's storage is closed");
    }
    boolean isClosed() { return closed; }
    void forget(Closeable stream) { streams.remove(stream); }

    /** The folder for one kind of file, which is created if necessary. */
    Path folder(String kind) throws IOException {
        Path parent = root.getParent();
        if (parent == null || !parent.toRealPath().equals(parent)) throw new AccessDeniedException(root.toString());
        return create(create(create(root).resolve(packageName)).resolve(kind));
    }
    private static Path create(Path folder) throws IOException {
        try {
            Files.createDirectory(folder, PRIVATE_FOLDER);
        } catch (FileAlreadyExistsException exists) {
            // It is checked like a new one.
        }
        check(folder, PRIVATE_FOLDER);
        return folder;
    }

    /** Refuses anything but a file or folder with these permissions, of this user, and with no other name. */
    static void check(Path path, FileAttribute<Set<PosixFilePermission>> wanted) throws IOException {
        boolean folder = wanted == PRIVATE_FOLDER;
        PosixFileAttributes found = Files.readAttributes(path, PosixFileAttributes.class, NOFOLLOW_LINKS);
        if (!(folder ? found.isDirectory() : found.isRegularFile()) || !found.permissions().equals(wanted.value())
                || !found.owner().equals(Files.getOwner(Paths.get("/proc/self")))
                || (!folder && !Integer.valueOf(1).equals(Files.getAttribute(path, "unix:nlink", NOFOLLOW_LINKS))))
            throw new AccessDeniedException(path.toString());
    }
    /** If there is a file, which then must be a right one. */
    static boolean exists(Path path) throws IOException {
        try {
            check(path, PRIVATE_FILE);
            return true;
        } catch (NoSuchFileException missing) {
            return false;
        }
    }

    Map<String, Object> readPreferences(String name) {
        try {
            Path path = folder(PREFERENCES).resolve(name);
            if (!exists(path)) return new HashMap<>();
            try (DataInputStream in = new DataInputStream(new BufferedInputStream(Files.newInputStream(path)))) {
                return PreferenceCodec.read(in);
            }
        } catch (IOException failure) {
            throw new UncheckedIOException(failure);
        }
    }

    /** In the background, one after the other. The result is whether it worked. */
    Future<Boolean> writePreferences(String name, Map<String, Object> values) {
        return writer.submit(() -> {
            try (AtomicOutput file = new AtomicOutput(this, PREFERENCES, name)) {
                DataOutputStream out = new DataOutputStream(new BufferedOutputStream(file));
                try {
                    PreferenceCodec.write(out, values);
                    out.flush();
                } catch (IOException | RuntimeException failure) {
                    file.abandon();
                    throw failure;
                }
            } catch (IOException failure) {
                System.err.println("DDB could not save preferences: " + failure);
                return false;
            }
            return true;
        });
    }

    /** Files that are still being written stay as they were. Preferences are all written. */
    @Override public synchronized void close() {
        closed = true;
        IOException failure = null;
        for (Closeable stream : streams) {
            try {
                if (stream instanceof AtomicOutput) ((AtomicOutput) stream).abandon();
                stream.close();
            } catch (IOException error) {
                failure = error;
            }
        }
        writer.shutdown();
        boolean interrupted = false;
        while (!writer.isTerminated()) {
            try {
                writer.awaitTermination(Long.MAX_VALUE, TimeUnit.NANOSECONDS);
            } catch (InterruptedException stopped) {
                interrupted = true;
            }
        }
        if (interrupted) Thread.currentThread().interrupt();
        if (failure != null) throw new UncheckedIOException(failure);
    }
}
