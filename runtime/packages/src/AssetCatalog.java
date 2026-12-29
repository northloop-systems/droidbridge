import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.NavigableSet;
import java.util.TreeSet;
import java.util.concurrent.Semaphore;

/** The assets of all APKs as one folder, and how much work may be spent on them. */
final class AssetCatalog {
    static final int CHUNK = ApkReader.CHUNK;
    static final int MAX_PATH = 1017;
    /** For the Java and the ARM64 side together, as a reader has no more. */
    private static final int MAX_OPEN = 4;
    private static final int MAX_NAMES = 32768;
    private static final int MAX_NAMES_IN_FOLDER = 16384;
    private static final long MAX_NAME_BYTES = 16L * 1024 * 1024;
    private static final long MAX_REQUESTS = 1_000_000;
    private static final long MAX_WORK = 32L * 1024 * 1024 * 1024;
    /** The largest asset, as for the app's two sides. */
    private static final long MAX_ASSET = 256L * 1024 * 1024;
    /** What a reader may decompress again for one read, as in seekable_deflate. */
    private static final long MAX_INNER_REPLAY = 64L * 1024 * 1024;
    /** And all in all, for each byte of the APK and on top of that. */
    private static final int MAX_OUTER_REPLAY = 5;
    private static final long MAX_OUTER_REPLAY_MORE = 128L * 1024 * 1024;

    record File(ApkReader apk, ApkReader.Profile profile) { }
    record Opened(File file, ApkReader.Asset asset) { }

    private final Map<String, File> files = new HashMap<>();
    private final Map<String, NavigableSet<String>> folders = new HashMap<>();
    private final Map<String, Integer> folderBytes = new HashMap<>();
    private final Semaphore handles = new Semaphore(MAX_OPEN);
    private long nameBytes;
    private int names;
    private long workLeft = MAX_WORK;
    private long requestsLeft = MAX_REQUESTS;
    private boolean closed;
    /** The other handles count up from 1 for each side. */
    private int nextFolder = 1 << 30;

    private static void require(boolean valid, String message) throws IOException {
        if (!valid) throw new IOException(message);
    }

    /** Adds all assets of an APK that was admitted. None may be in another APK too. */
    void add(ApkReader apk) throws IOException {
        int expected = apk.startAssets(), found = 0;
        ArrayDeque<String> left = new ArrayDeque<>(List.of(""));
        while (!left.isEmpty()) {
            String folder = left.removeFirst();
            require(!files.containsKey(folder), "an asset is a file and a folder");
            String[] children = apk.list(folder);
            require(children != null, "a folder of assets is gone");
            for (String child : children) {
                String path = folder.isEmpty() ? child : folder + "/" + child;
                addName(folder, child, path);
                ApkReader.Profile profile = apk.profile(path);
                if (profile == null) {
                    left.addLast(path);
                    continue;
                }
                require(!folders.containsKey(path) && files.putIfAbsent(path, new File(apk, profile)) == null,
                        "the same asset in two APKs");
                found++;
            }
            folders.computeIfAbsent(folder, key -> new TreeSet<>());
        }
        require(found == expected, "some assets are missing");
    }

    private void addName(String folder, String name, String path) throws IOException {
        int size = path.getBytes(StandardCharsets.UTF_8).length;
        nameBytes += size;
        require(name.indexOf('/') < 0 && size <= MAX_PATH && ++names <= MAX_NAMES && nameBytes <= MAX_NAME_BYTES, "too many or invalid assets");
        NavigableSet<String> all = folders.computeIfAbsent(folder, key -> new TreeSet<>());
        if (!all.add(name)) return;
        // A folder is listed in one answer, which has the number of names, and the length of each before it.
        int bytes = folderBytes.merge(folder, 2 + name.getBytes(StandardCharsets.UTF_8).length, Integer::sum);
        require(4 + bytes <= CHUNK && all.size() <= MAX_NAMES_IN_FOLDER, "too many assets in one folder");
    }

    /** What is in a folder, in order, or null if there is none. */
    NavigableSet<String> list(String folder) {
        NavigableSet<String> names = folders.get(folder);
        return names == null ? null : Collections.unmodifiableNavigableSet(names);
    }
    boolean isFile(String path) { return files.containsKey(path); }

    synchronized int nextFolderHandle() { return nextFolder++; }
    void takeHandle() throws IOException { require(handles.tryAcquire(), "too many open assets"); }
    void giveHandlesBack(int count) { handles.release(count); }

    /** Counts a request, which is refused if it could take more work than is left. */
    synchronized void charge(long work) throws IOException {
        require(!closed && requestsLeft > 0 && work >= 0 && work <= workLeft, "too much work for the app's assets");
        requestsLeft--;
        workLeft -= work;
    }
    private synchronized void settle(long charged, long used) throws IOException {
        require(used >= 0 && used <= charged, "reading an asset took too much work");
        workLeft += charged - used;
    }
    synchronized void close() { closed = true; }

    private static long outerLeft(ApkReader apk, ApkReader.Replay before) throws IOException {
        long most = apk.checkpoints == 0 ? 0 : apk.size * MAX_OUTER_REPLAY + MAX_OUTER_REPLAY_MORE;
        require(before.outer() <= most, "reading the APK took too much work");
        return most - before.outer();
    }

    /** The asset, or null if there is none. It takes one handle. */
    Opened open(String path) throws IOException {
        File file = files.get(path);
        if (file == null) return null;
        require(file.profile.size() <= MAX_ASSET, "the asset is too large");
        takeHandle();
        boolean opened = false;
        try {
            Opened asset = open(file, path);
            opened = true;
            return asset;
        } finally {
            if (!opened) handles.release();
        }
    }

    private Opened open(File file, String path) throws IOException {
        ApkReader apk = file.apk;
        synchronized (apk) {
            // Opening one reads all of it, to check its sum.
            long size = file.profile.size() + file.profile.compressed();
            ApkReader.Replay before = apk.replay(0);
            long charged = size + outerLeft(apk, before);
            charge(charged);
            ApkReader.Asset asset = apk.open(path);
            try {
                require(asset.length() == file.profile.size(), "the asset's length changed");
                settle(charged, size + apk.replay(asset.handle()).outer() - before.outer());
                return new Opened(file, asset);
            } catch (IOException failure) {
                apk.close(asset);
                throw failure;
            }
        }
    }

    int read(Opened opened, long offset, byte[] buffer, int wanted) throws IOException {
        ApkReader apk = opened.file.apk;
        int handle = opened.asset.handle();
        synchronized (apk) {
            ApkReader.Replay before = apk.replay(handle);
            long charged = wanted + outerLeft(apk, before) + MAX_INNER_REPLAY;
            charge(charged);
            int count = apk.read(opened.asset, offset, buffer, wanted);
            ApkReader.Replay after = apk.replay(handle);
            settle(charged, count + after.outer() - before.outer() + after.inner() - before.inner());
            return count;
        }
    }

    void close(Opened opened) throws IOException {
        try {
            opened.file.apk.close(opened.asset);
        } finally {
            handles.release();
        }
    }
}
