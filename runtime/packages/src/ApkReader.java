import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/**
 * One APK inside the bundle, read by a ddb-nested-apk-reader of its own. First its bytes can be
 * read, then its identity, and at last only its assets, each of which there is no way back from.
 */
final class ApkReader implements AutoCloseable {
    static final int CHUNK = 128 * 1024;
    static final long MAX_SIZE = 2L * 1024 * 1024 * 1024;
    private static final int MIN_ZIP = 22;
    private static final int MAX_CHECKPOINTS = 513;
    private static final int MAX_DICTIONARIES = 17 * 1024 * 1024;
    private static final int MAX_MANIFEST = 1024 * 1024;
    private static final int MAX_ABIS = 5;
    private static final int MAX_ABI = 16;
    private static final int MAX_ASSETS = 16384;
    private static final int MAX_PATH = 1024;
    // In place of an offset, these ask for something else than bytes.
    private static final long START_ASSETS = -1;
    private static final long IDENTITY = -2;
    private static final long ASSET_ONLY = -3;
    // And these are for the assets.
    private static final int OPEN = 1;
    private static final int READ = 2;
    private static final int CLOSE = 3;
    private static final int LIST = 4;
    private static final int PROFILE = 5;
    private static final int REPLAY = 6;

    record Asset(int handle, long length) { }
    record Profile(long size, long compressed) { }
    /** How much had to be decompressed again, of the APK and of one asset. */
    record Replay(long outer, long inner) { }

    private final Process reader;
    private final DataOutputStream requests;
    private final DataInputStream replies;
    final long size;
    /** 0 if the APK is not compressed in the bundle. */
    final int checkpoints;

    ApkReader(Path program, Path bundle, String member) throws IOException {
        reader = new ProcessBuilder(program.toString(), bundle.toString(), member).redirectError(ProcessBuilder.Redirect.INHERIT).start();
        requests = new DataOutputStream(new BufferedOutputStream(reader.getOutputStream()));
        replies = new DataInputStream(new BufferedInputStream(reader.getInputStream()));
        try {
            expect("DDBAPK01");
            size = replies.readLong();
            long compressed = replies.readLong();
            checkpoints = replies.readInt();
            int dictionaries = replies.readInt();
            require(size >= MIN_ZIP && size <= MAX_SIZE && compressed > 0 && compressed <= MAX_SIZE
                    && checkpoints >= 0 && checkpoints <= MAX_CHECKPOINTS
                    && dictionaries >= 0 && dictionaries <= MAX_DICTIONARIES, "size of the APK");
        } catch (IOException failure) {
            kill();
            throw failure;
        }
    }

    private static void require(boolean valid, String what) throws IOException {
        if (!valid) throw new IOException("the APK reader gave an invalid " + what);
    }
    private void expect(String mark) throws IOException {
        byte[] found = replies.readNBytes(mark.length());
        require(Arrays.equals(found, mark.getBytes(StandardCharsets.US_ASCII)), "answer instead of " + mark);
    }

    synchronized void read(long offset, byte[] buffer, int count) throws IOException {
        Objects.checkFromIndexSize(offset, count, size);
        if (count < 1 || count > CHUNK || count > buffer.length) throw new IOException("invalid read of " + count + " bytes");
        ask(offset, count);
        replies.readFully(buffer, 0, count);
    }

    private void ask(long offset, int count) throws IOException {
        requests.writeLong(offset);
        requests.writeInt(count);
        requests.flush();
    }

    /** How large the assets are if there is nothing else that matters in the APK, or 0. */
    synchronized long assetOnlySize() throws IOException {
        ask(ASSET_ONLY, 0);
        expect("DDBROLE1");
        long expanded = replies.readLong();
        require(expanded >= 0 && expanded <= MAX_SIZE, "size of the assets");
        return expanded;
    }

    synchronized InstallIdentity identity() throws IOException {
        ask(IDENTITY, 0);
        expect("DDBID001");
        int length = replies.readInt();
        require(length >= 8 && length <= MAX_MANIFEST, "manifest");
        byte[] manifest = new byte[length];
        replies.readFully(manifest);
        int count = replies.readUnsignedByte();
        require(count <= MAX_ABIS, "number of architectures");
        Set<String> abis = new HashSet<>();
        for (int i = 0; i < count; i++) {
            int size = replies.readUnsignedByte();
            require(size > 0 && size <= MAX_ABI, "architecture");
            byte[] name = new byte[size];
            replies.readFully(name);
            require(abis.add(new String(name, StandardCharsets.US_ASCII)), "repeated architecture");
        }
        return InstallIdentity.parse(manifest, abis);
    }

    /** From here on there are only assets. The result is how many. */
    synchronized int startAssets() throws IOException {
        ask(START_ASSETS, 0);
        expect("DDBAST01");
        int count = replies.readInt();
        require(count >= 0 && count <= MAX_ASSETS, "number of assets");
        return count;
    }

    private void askForPath(int what, String path) throws IOException {
        byte[] name = path.getBytes(StandardCharsets.UTF_8);
        if (name.length > MAX_PATH) throw new IOException("asset path too long");
        requests.writeByte(what);
        requests.writeShort(name.length);
        requests.write(name);
        requests.flush();
    }

    /** What is in a folder, or null if it is none. */
    synchronized String[] list(String folder) throws IOException {
        askForPath(LIST, folder);
        int count = replies.readInt();
        if (count == -1) return null;
        require(count >= 0 && count <= MAX_ASSETS, "number of names");
        String[] names = new String[count];
        for (int i = 0; i < count; i++) {
            int size = replies.readUnsignedShort();
            require(size > 0 && size <= MAX_PATH, "name of an asset");
            byte[] name = new byte[size];
            replies.readFully(name);
            names[i] = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(name)).toString();
        }
        return names;
    }

    /** The sizes of a file, or null if it is none. */
    synchronized Profile profile(String path) throws IOException {
        askForPath(PROFILE, path);
        long full = replies.readLong();
        if (full == -1) return null;
        long compressed = replies.readLong();
        require(full >= 0 && full <= MAX_SIZE && compressed >= 0 && compressed <= MAX_SIZE, "size of an asset");
        return new Profile(full, compressed);
    }

    synchronized Asset open(String path) throws IOException {
        askForPath(OPEN, path);
        int handle = replies.readInt();
        require(handle > 0, "asset");
        long length = replies.readLong();
        require(length >= 0 && length <= MAX_SIZE, "length of an asset");
        return new Asset(handle, length);
    }

    /** Reads up to this many bytes, and at least one. */
    synchronized int read(Asset asset, long offset, byte[] buffer, int wanted) throws IOException {
        int count = (int) Math.min(wanted, asset.length - offset);
        if (offset < 0 || count < 1 || count > CHUNK || wanted > buffer.length) throw new IOException("invalid read of an asset");
        requests.writeByte(READ);
        requests.writeInt(asset.handle);
        requests.writeLong(offset);
        requests.writeInt(count);
        requests.flush();
        int found = replies.readInt();
        require(found > 0 && found <= count, "part of an asset");
        replies.readFully(buffer, 0, found);
        return found;
    }

    synchronized Replay replay(int handle) throws IOException {
        requests.writeByte(REPLAY);
        requests.writeInt(handle);
        requests.flush();
        long outer = replies.readLong(), inner = replies.readLong();
        require(outer >= 0 && inner >= 0, "amount of work");
        return new Replay(outer, inner);
    }

    synchronized void close(Asset asset) throws IOException {
        requests.writeByte(CLOSE);
        requests.writeInt(asset.handle);
        requests.flush();
        require(replies.readUnsignedByte() == 1, "answer to closing an asset");
    }

    void kill() { reader.destroyForcibly(); }

    @Override public void close() throws IOException {
        try {
            requests.close();
            if (!reader.waitFor(4, TimeUnit.SECONDS) || reader.exitValue() != 0) throw new IOException("the APK reader failed");
            require(replies.read() == -1, "answer that nobody asked for");
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted while the APK reader finished", stopped);
        } finally {
            kill();
            replies.close();
        }
    }
}
