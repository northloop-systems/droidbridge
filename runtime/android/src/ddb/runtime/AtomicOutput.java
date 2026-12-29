package ddb.runtime;

import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SecureDirectoryStream;
import java.nio.file.attribute.BasicFileAttributeView;
import java.nio.file.attribute.BasicFileAttributes;

import static java.nio.file.LinkOption.NOFOLLOW_LINKS;

/** Writes a new file next to the old one, and puts it in its place when closed, or never. */
final class AtomicOutput extends FileOutputStream {
    private final AppStorage storage;
    private final String kind;
    private final Path target;
    private final Path temporary;
    /** The folder itself, also if another one is put in its place meanwhile. */
    private final SecureDirectoryStream<Path> folder;
    private boolean abandoned;
    private boolean closed;

    AtomicOutput(AppStorage storage, String kind, String name) throws IOException {
        this(storage, kind, storage.folder(kind).resolve(name));
    }
    private AtomicOutput(AppStorage storage, String kind, Path target) throws IOException {
        this(storage, kind, target, create(target));
    }
    private AtomicOutput(AppStorage storage, String kind, Path target, Path temporary) throws IOException {
        super(temporary.toFile());
        this.storage = storage;
        this.kind = kind;
        this.target = target;
        this.temporary = temporary;
        try {
            folder = open(target.getParent());
        } catch (IOException failure) {
            super.close();
            Files.deleteIfExists(temporary);
            throw failure;
        }
    }

    private static Path create(Path target) throws IOException {
        AppStorage.exists(target);
        return Files.createTempFile(target.getParent(), ".ddb-", ".tmp", AppStorage.PRIVATE_FILE);
    }
    private static SecureDirectoryStream<Path> open(Path folder) throws IOException {
        DirectoryStream<Path> stream = Files.newDirectoryStream(folder);
        if (stream instanceof SecureDirectoryStream) return (SecureDirectoryStream<Path>) stream;
        stream.close();
        throw new IOException("the system cannot hold on to a folder");
    }

    /** Starts with what the old file has. */
    void copyOld() throws IOException {
        try {
            if (AppStorage.exists(target)) Files.copy(target, this);
        } catch (IOException failure) {
            abandon();
            close();
            throw failure;
        }
    }

    /** Leaves the old file alone. */
    void abandon() { abandoned = true; }

    @Override public void write(int value) throws IOException {
        write(new byte[] {(byte) value}, 0, 1);
    }
    @Override public void write(byte[] bytes) throws IOException { write(bytes, 0, bytes.length); }
    @Override public void write(byte[] bytes, int offset, int length) throws IOException {
        try {
            super.write(bytes, offset, length);
        } catch (IOException failure) {
            abandon();
            throw failure;
        }
    }

    @Override public synchronized void close() throws IOException {
        if (closed) return;
        closed = true;
        boolean moved = false;
        try {
            try {
                if (!abandoned) getFD().sync();
            } finally {
                super.close();
            }
            if (abandoned) return;
            if (storage.isClosed() && kind.equals(AppStorage.FILES)) throw new IOException("the app's storage is closed");
            storage.folder(kind);
            AppStorage.check(temporary, AppStorage.PRIVATE_FILE);
            AppStorage.exists(target);
            if (!key(folder).equals(Files.readAttributes(target.getParent(), BasicFileAttributes.class, NOFOLLOW_LINKS).fileKey()))
                throw new IOException("the folder was replaced");
            folder.move(temporary.getFileName(), folder, target.getFileName());
            moved = true;
        } finally {
            storage.forget(this);
            try {
                if (!moved) folder.deleteFile(temporary.getFileName());
            } finally {
                folder.close();
            }
        }
    }

    private static Object key(SecureDirectoryStream<Path> folder) throws IOException {
        return folder.getFileAttributeView(BasicFileAttributeView.class).readAttributes().fileKey();
    }
}
