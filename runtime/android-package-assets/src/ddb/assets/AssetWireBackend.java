package ddb.assets;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.Closeable;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** Private broker wire adaptors share one strictly bounded codec. */
final class AssetWireBackend implements AssetBackend {
    private static final byte[] MAGIC = "DDBAST02".getBytes(StandardCharsets.US_ASCII);
    private static final int MAX_PATH = 1017;
    private final Closeable channel;
    private final DataInputStream input;
    private final DataOutputStream output;
    private boolean closed;

    AssetWireBackend(InputStream receive, OutputStream send, Closeable channel)
            throws IOException {
        this.channel = channel;
        input = new DataInputStream(new BufferedInputStream(receive));
        output = new DataOutputStream(new BufferedOutputStream(send));
        if (!Arrays.equals(input.readNBytes(MAGIC.length), MAGIC))
            throw new IOException("asset service did not admit the inherited client");
    }

    private void active() throws IOException {
        if (closed) throw new IOException("signed asset backend is closed");
    }

    private static byte[] path(String name, boolean root) throws IOException {
        if (name == null || (!root && name.isEmpty()) || name.contains("\\") || name.contains(":")
                || name.codePoints().anyMatch(Character::isISOControl)) throw new IOException("invalid asset path");
        if (!name.isEmpty()) {
            String[] pieces = name.split("/", -1);
            if (pieces.length > 32 || Arrays.stream(pieces).anyMatch(p -> p.isEmpty() || p.equals(".") || p.equals("..")))
                throw new IOException("invalid relative asset path");
        }
        ByteBuffer encoded = StandardCharsets.UTF_8.newEncoder().encode(java.nio.CharBuffer.wrap(name));
        if (encoded.remaining() > MAX_PATH) throw new IOException("asset path exceeds wire bound");
        byte[] bytes = new byte[encoded.remaining()];
        encoded.get(bytes);
        return bytes;
    }

    private void sendPath(int op, byte[] name) throws IOException {
        output.writeByte(op);
        output.writeShort(name.length);
        output.write(name);
        output.flush();
    }

    private IOException terminal(IOException e) {
        closed = true;
        try { channel.close(); } catch (IOException shutdown) { e.addSuppressed(shutdown); }
        return e;
    }

    @Override public synchronized AssetFile open(String name) throws IOException {
        active();
        byte[] encoded = path(name, false);
        int id;
        long length = 0;
        try {
            sendPath(1, encoded);
            id = input.readInt();
            if (id < 0) throw new IOException("invalid asset handle");
            if (id != 0) {
                length = input.readLong();
                if (length < 0 || length > 256L * 1024 * 1024) throw new IOException("invalid asset length");
            }
        } catch (IOException failure) {
            throw terminal(failure);
        }
        if (id == 0) throw new FileNotFoundException("asset does not exist");
        return new RemoteFile(id, length);
    }

    @Override public synchronized String[] list(String directory) throws IOException {
        active();
        byte[] encoded = path(directory, true);
        String[] result = null;
        try {
            sendPath(4, encoded);
            int count = input.readInt();
            if (count != -1) {
                if (count < 0 || count > 16384) throw new IOException("invalid asset list count");
                result = new String[count];
                int bytes = 4;
                for (int i = 0; i < count; i++) {
                    int n = input.readUnsignedShort();
                    bytes += n + 2;
                    if (n == 0 || n > MAX_PATH || bytes > MAX_READ_BYTES) throw new IOException("invalid asset list length");
                    byte[] raw = new byte[n];
                    input.readFully(raw);
                    String child = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(raw)).toString();
                    path(child, false);
                    if (child.contains("/") || (i > 0 && result[i - 1].compareTo(child) >= 0))
                        throw new IOException("invalid asset list child");
                    result[i] = child;
                }
            }
        } catch (IOException failure) {
            throw terminal(failure);
        }
        if (result == null) throw new FileNotFoundException("asset directory does not exist");
        return result;
    }

    @Override public synchronized void close() throws IOException {
        if (closed) return;
        closed = true;
        try {
            output.writeByte(0);
            output.flush();
            if (input.readUnsignedByte() != 1) throw new IOException("asset service did not revoke the client");
        } finally {
            channel.close();
        }
    }

    private final class RemoteFile implements AssetFile {
        private final int id;
        private final long bytes;
        private boolean released;
        RemoteFile(int id, long bytes) { this.id = id; this.bytes = bytes; }

        private void alive() throws IOException {
            active();
            if (released) throw new IOException("signed asset handle is closed");
        }

        @Override public long length() throws IOException {
            synchronized (AssetWireBackend.this) { alive(); return bytes; }
        }

        @Override public int readAt(long offset, byte[] dest, int at, int len) throws IOException {
            synchronized (AssetWireBackend.this) {
                alive();
                if (dest == null || offset < 0 || offset > bytes || len < 0
                        || len > MAX_READ_BYTES || at < 0 || at > dest.length || len > dest.length - at)
                    throw new IOException("invalid asset range");
                if (len == 0) return 0;
                if (offset == bytes) return -1;
                try {
                    output.writeByte(2);
                    output.writeInt(id);
                    output.writeLong(offset);
                    output.writeInt(len);
                    output.flush();
                    int n = input.readInt();
                    if (n <= 0 || n > len || n > bytes - offset) throw new IOException("invalid asset range response");
                    byte[] verified = new byte[n];
                    input.readFully(verified);
                    System.arraycopy(verified, 0, dest, at, n);
                    return n;
                } catch (IOException failure) { throw terminal(failure); }
            }
        }

        @Override public void close() throws IOException {
            synchronized (AssetWireBackend.this) {
                if (released) return;
                released = true;
                if (closed) return;
                try {
                    output.writeByte(3);
                    output.writeInt(id);
                    output.flush();
                    if (input.readUnsignedByte() != 1) throw new IOException("asset service failed to release handle");
                } catch (IOException failure) { throw terminal(failure); }
            }
        }
    }
}
