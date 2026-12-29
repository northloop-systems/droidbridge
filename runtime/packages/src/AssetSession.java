import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;
import java.util.NavigableSet;

/** Answers one side of the app, by the format in the README. It ends at the first thing that is wrong. */
final class AssetSession {
    private static final byte[] MARK = "DDBAST02".getBytes(StandardCharsets.US_ASCII);
    private static final int MAX_DEPTH = 32;
    private static final int DONE = 1;
    private static final int NONE = 0;

    private final AssetCatalog catalog;
    private final DataInputStream in;
    private final DataOutputStream out;
    private final Map<Integer, AssetCatalog.Opened> files = new HashMap<>();
    private final Map<Integer, Folder> folders = new HashMap<>();
    private final byte[] buffer = new byte[AssetCatalog.CHUNK];
    private int nextFile = 1;

    /** Goes through the files of a folder, but not its folders, as Android's AAssetDir does. */
    private final class Folder {
        private final NavigableSet<String> names;
        private final String prefix;
        private Iterator<String> next;

        Folder(String path, NavigableSet<String> names) {
            this.names = names;
            prefix = path.isEmpty() ? "" : path + "/";
            rewind();
        }
        void rewind() { next = names.stream().filter(name -> catalog.isFile(prefix + name)).iterator(); }
    }

    AssetSession(AssetCatalog catalog, DataInputStream in, DataOutputStream out) {
        this.catalog = catalog;
        this.in = in;
        this.out = out;
    }

    /** Until the other side ends it, or goes away without having asked for anything. */
    void run() throws IOException {
        try {
            out.write(MARK);
            out.flush();
            boolean used = false;
            for (int request; (request = in.read()) >= 0; used = true) {
                catalog.charge(0);
                if (request == 0) {
                    closeAll();
                    out.writeByte(DONE);
                    out.flush();
                    return;
                }
                answer(request);
                out.flush();
            }
            if (used) throw new IOException("the app's asset pipe ended without a word");
        } finally {
            closeAll();
        }
    }

    private void answer(int request) throws IOException {
        switch (request) {
            case 1 -> open(readPath());
            case 2 -> read(file(in.readInt()), in.readLong(), in.readInt());
            case 3 -> {
                int handle = in.readInt();
                AssetCatalog.Opened file = file(handle);
                files.remove(handle);
                catalog.close(file);
                out.writeByte(DONE);
            }
            case 4 -> list(readPath());
            case 5 -> openFolder(readPath());
            case 6 -> {
                Iterator<String> names = folder(in.readInt()).next;
                writeName(names.hasNext() ? names.next() : "");
            }
            case 7 -> {
                folder(in.readInt()).rewind();
                out.writeByte(DONE);
            }
            case 8 -> {
                int handle = in.readInt();
                folder(handle);
                folders.remove(handle);
                catalog.giveHandlesBack(1);
                out.writeByte(DONE);
            }
            default -> throw new IOException("unknown request for an asset");
        }
    }

    private void open(String path) throws IOException {
        AssetCatalog.Opened file = catalog.open(path);
        if (file == null) {
            out.writeInt(NONE);
            return;
        }
        files.put(nextFile, file);
        out.writeInt(nextFile++);
        out.writeLong(file.asset().length());
    }

    private void read(AssetCatalog.Opened file, long offset, int wanted) throws IOException {
        long length = file.asset().length();
        if (offset < 0 || offset > length || wanted < 0 || wanted > buffer.length) throw new IOException("read outside of the asset");
        int count = wanted == 0 || offset == length ? 0 : catalog.read(file, offset, buffer, wanted);
        out.writeInt(count);
        out.write(buffer, 0, count);
    }

    private void list(String path) throws IOException {
        NavigableSet<String> names = catalog.list(path);
        out.writeInt(names == null ? -1 : names.size());
        if (names != null) for (String name : names) writeName(name);
    }

    private void openFolder(String path) throws IOException {
        NavigableSet<String> names = catalog.list(path);
        if (names == null) {
            out.writeInt(NONE);
            return;
        }
        catalog.takeHandle();
        int handle = catalog.nextFolderHandle();
        folders.put(handle, new Folder(path, names));
        out.writeInt(handle);
    }

    private AssetCatalog.Opened file(int handle) throws IOException {
        AssetCatalog.Opened file = files.get(handle);
        if (file == null) throw new IOException("the asset is not open");
        return file;
    }
    private Folder folder(int handle) throws IOException {
        Folder folder = folders.get(handle);
        if (folder == null) throw new IOException("the folder of assets is not open");
        return folder;
    }

    private void writeName(String name) throws IOException {
        byte[] bytes = name.getBytes(StandardCharsets.UTF_8);
        out.writeShort(bytes.length);
        out.write(bytes);
    }

    private String readPath() throws IOException {
        int size = in.readUnsignedShort();
        if (size > AssetCatalog.MAX_PATH) throw new IOException("asset path too long");
        byte[] bytes = in.readNBytes(size);
        if (bytes.length != size) throw new EOFException();
        String path = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
        if (path.isEmpty()) return path;
        String[] parts = path.split("/", -1);
        if (path.contains("\\") || path.contains(":") || path.chars().anyMatch(Character::isISOControl) || parts.length > MAX_DEPTH
                || Arrays.stream(parts).anyMatch(part -> part.isEmpty() || part.equals(".") || part.equals("..")))
            throw new IOException("invalid asset path");
        return path;
    }

    private void closeAll() throws IOException {
        catalog.giveHandlesBack(folders.size());
        folders.clear();
        IOException failure = null;
        for (AssetCatalog.Opened file : files.values()) {
            try {
                catalog.close(file);
            } catch (IOException error) {
                failure = error;
            }
        }
        files.clear();
        if (failure != null) throw failure;
    }
}
