import com.android.apksig.ApkVerifier;
import com.android.apksig.util.DataSink;
import com.android.apksig.util.DataSource;
import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** APK verification over an indexed read-only view, without an expanded APK file. */
public final class VerifyNestedApk {
    private static final int CHUNK = 128 * 1024;
    private static final int MAX_BUFFER = 16 * 1024 * 1024;
    private static final long LIMIT = 2L * 1024 * 1024 * 1024;

    private static void bounds(long total, long offset, long count) {
        if (offset < 0 || count < 0 || offset > total || count > total - offset)
            throw new IndexOutOfBoundsException("range exceeds nested APK size");
    }

    static final class Bridge implements AutoCloseable {
        final Process reader;
        final DataOutputStream requests;
        final DataInputStream replies;
        final long size;
        final long compressed;
        final int checkpoints;
        final int dictionaryBytes;

        Bridge(String readerPath, String bundle, String member) throws IOException {
            reader = new ProcessBuilder(readerPath, bundle, member).redirectError(ProcessBuilder.Redirect.INHERIT).start();
            requests = new DataOutputStream(new BufferedOutputStream(reader.getOutputStream()));
            replies = new DataInputStream(new BufferedInputStream(reader.getInputStream()));
            try {
                byte[] magic = new byte[8];
                replies.readFully(magic);
                if (!Arrays.equals(magic, "DDBAPK01".getBytes(StandardCharsets.US_ASCII)))
                    throw new IOException("wrong APK read protocol");
                size = replies.readLong();
                compressed = replies.readLong();
                checkpoints = replies.readInt();
                dictionaryBytes = replies.readInt();
                if (size < 22 || size > LIMIT || compressed <= 0 || compressed > LIMIT || checkpoints < 0
                        || checkpoints > 513 || dictionaryBytes < 0 || dictionaryBytes > 17 * 1024 * 1024)
                    throw new IOException("APK reader exceeded its admission profile");
            } catch (IOException failure) {
                reader.destroyForcibly();
                throw failure;
            }
        }

        synchronized void read(long offset, byte[] buffer, int count) throws IOException {
            bounds(size, offset, count);
            if (count < 1 || count > CHUNK || count > buffer.length) throw new IOException("invalid APK read chunk");
            requests.writeLong(offset);
            requests.writeInt(count);
            requests.flush();
            replies.readFully(buffer, 0, count);
        }

        // The trusted installer calls only after verifying this same open
        // view's signature; zero means it is not a strict asset-only member.
        synchronized long assetOnlyExtent() throws IOException {
            requests.writeLong(-3L);
            requests.writeInt(0);
            requests.flush();
            byte[] magic = new byte[8];
            replies.readFully(magic);
            long expanded = replies.readLong();
            if (!Arrays.equals(magic, "DDBROLE1".getBytes(StandardCharsets.US_ASCII))
                    || expanded < 0 || expanded > 1792L * 1024 * 1024)
                throw new IOException("invalid verified asset-only classification");
            return expanded;
        }

        synchronized InstallIdentity.Member identity() throws IOException {
            requests.writeLong(-2L);
            requests.writeInt(0);
            requests.flush();
            byte[] magic = new byte[8];
            replies.readFully(magic);
            if (!Arrays.equals(magic, "DDBID001".getBytes(StandardCharsets.US_ASCII)))
                throw new IOException("wrong signed APK identity channel");
            int length = replies.readInt();
            if (length < 8 || length > 1024 * 1024) throw new IOException("manifest exceeds install bounds");
            byte[] manifest = new byte[length];
            replies.readFully(manifest);
            int count = replies.readUnsignedByte();
            if (count > 5) throw new IOException("native ABI count exceeds limit");
            Set<String> abis = new HashSet<>();
            for (int i = 0; i < count; i++) {
                int n = replies.readUnsignedByte();
                if (n == 0 || n > 16) throw new IOException("invalid native ABI length");
                byte[] raw = new byte[n];
                replies.readFully(raw);
                if (!abis.add(new String(raw, StandardCharsets.US_ASCII))) throw new IOException("duplicate native ABI");
            }
            return InstallIdentity.parse(manifest, abis);
        }

        synchronized String[] list(String path) throws IOException {
            requests.writeByte(4);
            name(path);
            requests.flush();
            int count = replies.readInt();
            if (count == -1) return null;
            if (count < 0 || count > 16384) throw new IOException("invalid asset list extent");
            String[] result = new String[count];
            for (int i = 0; i < count; i++) {
                int n = replies.readUnsignedShort();
                if (n == 0 || n > 1017) throw new IOException("invalid asset child extent");
                byte[] child = new byte[n];
                replies.readFully(child);
                result[i] = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(child)).toString();
            }
            return result;
        }

        record Profile(long size, long compressed) {}
        record Replay(long outer, long inner) {}

        synchronized Replay replay(int handle) throws IOException {
            requests.writeByte(6);
            requests.writeInt(handle);
            requests.flush();
            long outer = replies.readLong(), inner = replies.readLong();
            if (outer < 0 || inner < 0) throw new IOException("invalid signed-asset replay accounting");
            return new Replay(outer, inner);
        }

        synchronized Profile profile(String path) throws IOException {
            requests.writeByte(5);
            name(path);
            requests.flush();
            long size = replies.readLong();
            if (size == -1) return null;
            long compressed = replies.readLong();
            if (size < 0 || size > LIMIT || compressed < 0 || compressed > LIMIT) throw new IOException("invalid asset profile");
            return new Profile(size, compressed);
        }

        synchronized int beginAssets() throws IOException {
            requests.writeLong(-1L);
            requests.writeInt(0);
            requests.flush();
            byte[] magic = new byte[8];
            replies.readFully(magic);
            if (!Arrays.equals(magic, "DDBAST01".getBytes(StandardCharsets.US_ASCII)))
                throw new IOException("wrong authenticated APK asset channel");
            int assets = replies.readInt();
            if (assets < 0 || assets > 16384) throw new IOException("asset count exceeds limit");
            return assets;
        }

        private void name(String path) throws IOException {
            byte[] utf8 = path.getBytes(StandardCharsets.UTF_8);
            if (utf8.length > 1024) throw new IOException("asset path exceeds limit");
            requests.writeShort(utf8.length);
            requests.write(utf8);
        }

        synchronized Asset open(String pathname) throws IOException {
            requests.writeByte(1);
            name(pathname);
            requests.flush();
            int handle = replies.readInt();
            if (handle <= 0) throw new IOException("requested authored asset is unavailable");
            long len = replies.readLong();
            if (len < 0 || len > LIMIT) throw new IOException("asset length exceeds limit");
            return new Asset(handle, len);
        }

        synchronized int read(Asset asset, long offset, byte[] dest) throws IOException {
            return read(asset, offset, dest, dest.length);
        }

        synchronized int read(Asset asset, long offset, byte[] dest, int desired) throws IOException {
            int count = (int)Math.min(desired, asset.length - offset);
            if (desired > dest.length) throw new IOException("invalid asset destination");
            if (count <= 0 || count > CHUNK) throw new IOException("asset receipt read bounds");
            requests.writeByte(2);
            requests.writeInt(asset.handle);
            requests.writeLong(offset);
            requests.writeInt(count);
            requests.flush();
            int got = replies.readInt();
            if (got <= 0 || got > count) throw new IOException("asset reader returned wrong extent");
            replies.readFully(dest, 0, got);
            return got;
        }

        synchronized void close(Asset asset) throws IOException {
            requests.writeByte(3);
            requests.writeInt(asset.handle);
            requests.flush();
            if (replies.readUnsignedByte() != 1) throw new IOException("asset handle did not close");
        }

        @Override public void close() throws IOException {
            try {
                requests.close();
                if (!reader.waitFor(4, TimeUnit.SECONDS) || reader.exitValue() != 0)
                    throw new IOException("read-only APK reader did not complete cleanly");
                if (replies.read() != -1) throw new IOException("excess APK read protocol bytes");
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                throw new IOException("APK verification interrupted", interrupted);
            } finally {
                reader.destroyForcibly();
                replies.close();
            }
        }
    }

    static final class Asset {
        final int handle;
        final long length;
        Asset(int handle, long length) { this.handle = handle; this.length = length; }
    }

    private static String hex(byte[] bytes) {
        StringBuilder output = new StringBuilder();
        char[] digits = "0123456789abcdef".toCharArray();
        for (byte b : bytes) {
            output.append(digits[(b >>> 4) & 15]);
            output.append(digits[b & 15]);
        }
        return output.toString();
    }

    private static void emitAssetReceipt(Bridge bridge, String path) throws Exception {
        Asset asset = bridge.open(path);
        try {
            // Use only a bounded probe window, never unpack an asset file. The
            // authored regression uses <=16 MiB of streamed content for exact SHA.
            if (asset.length > MAX_BUFFER) throw new IOException("asset receipt cap");
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            long at = 0;
            byte[] buffer = new byte[CHUNK];
            while (at < asset.length) {
                int n = bridge.read(asset, at, buffer);
                digest.update(buffer, 0, n);
                at += n;
            }
            System.out.printf("Verified asset stream: bytes=%d SHA-256=%s expanded_disk_bytes=0%n",
                    at, hex(digest.digest()));
        } finally {
            bridge.close(asset);
        }
    }

    static final class Slice implements DataSource {
        final Bridge bridge;
        final long base;
        final long size;

        Slice(Bridge bridge, long base, long size) {
            bounds(bridge.size, base, size);
            this.bridge = bridge;
            this.base = base;
            this.size = size;
        }

        @Override public long size() { return size; }

        @Override public DataSource slice(long offset, long length) {
            bounds(size, offset, length);
            return new Slice(bridge, base + offset, length);
        }

        @Override public ByteBuffer getByteBuffer(long offset, int count) throws IOException {
            bounds(size, offset, count);
            if (count > MAX_BUFFER) throw new IOException("APK verification buffer cap");
            ByteBuffer buffer = ByteBuffer.allocate(count);
            copyTo(offset, count, buffer);
            buffer.flip();
            return buffer;
        }

        @Override public void copyTo(long offset, int count, ByteBuffer dest) throws IOException {
            bounds(size, offset, count);
            if (count > dest.remaining()) throw new IOException("insufficient APK verification buffer");
            feed(offset, count, new DataSink() {
                @Override public void consume(byte[] buf, int start, int length) { dest.put(buf, start, length); }
                @Override public void consume(ByteBuffer buf) { dest.put(buf); }
            });
        }

        @Override public void feed(long offset, long count, DataSink sink) throws IOException {
            bounds(size, offset, count);
            if (count == 0) return;
            byte[] buffer = new byte[(int)Math.min(CHUNK, count)];
            long fetched = 0;
            while (fetched < count) {
                int now = (int)Math.min(buffer.length, count - fetched);
                bridge.read(base + offset + fetched, buffer, now);
                sink.consume(buffer, 0, now);
                fetched += now;
            }
        }
    }

    private static final class Rejected extends Exception {
        private static final long serialVersionUID = 1L;
        final int status;
        Rejected(int status, String message) { super(message); this.status = status; }
    }

    public static void main(String[] args) {
        if (args.length < 3 || args.length > 12) {
            System.err.println("DDB verifier expects a trusted reader, stable local archive and exact APK member(s)");
            System.exit(2);
        }
        byte[] expectedCert = null;
        int first = 2;
        boolean catalog = false;
        String asset = null;
        if ("--catalog".equals(args[first])) {
            catalog = true;
            first++;
        } else if ("--asset-receipt".equals(args[first]) && args.length >= 5) {
            catalog = true;
            asset = args[first + 1];
            first += 2;
        }
        if (first >= args.length || args.length - first > 8) {
            System.err.println("DDB verifier requires at least one exact nested APK member");
            System.exit(2);
        }
        try {
            for (int i = first; i < args.length; i++) {
                long expanded, compressed;
                int points, dict;
                boolean v2, v3;
                byte[] certificate;
                try (Bridge bridge = new Bridge(args[0], args[1], args[i])) {
                    ApkVerifier.Result result = new ApkVerifier.Builder(new Slice(bridge, 0, bridge.size)).build().verify();
                    v2 = result.isVerifiedUsingV2Scheme();
                    v3 = result.isVerifiedUsingV3Scheme() || result.isVerifiedUsingV31Scheme();
                    List<X509Certificate> signers = result.getSignerCertificates();
                    if (!result.isVerified() || (!v2 && !v3) || signers.size() != 1) {
                        throw new Rejected(3, "Official APK signature verification rejected member " + (i - first + 1)
                                + " (or not exactly one v2/v3 signer).");
                    }
                    certificate = MessageDigest.getInstance("SHA-256").digest(signers.get(0).getEncoded());
                    if (expectedCert == null) expectedCert = certificate;
                    else if (!MessageDigest.isEqual(expectedCert, certificate)) {
                        throw new Rejected(4, "Different signing certificates across verified nested APKs.");
                    }
                    if (catalog && i == args.length - 1) {
                        System.out.printf("Verified APK asset catalog: %d files, no extracted payloads.%n", bridge.beginAssets());
                        if (asset != null) emitAssetReceipt(bridge, asset);
                    }
                    expanded = bridge.size;
                    compressed = bridge.compressed;
                    points = bridge.checkpoints;
                    dict = bridge.dictionaryBytes;
                }
                System.out.printf("Member %d: ZIP CRC and APK signature verified, expanded=%d compressed=%d checkpoints=%d dictionary_bytes=%d expanded_disk_bytes=0 v2=%s v3=%s%n",
                        i - first + 1, expanded, compressed, points, dict, v2, v3);
            }
            System.out.printf("Verified %d original APK member(s) with one matching signing certificate; no installation or execution.%n",
                    args.length - first);
        } catch (Rejected rejection) {
            System.err.println(rejection.getMessage());
            System.exit(rejection.status);
        } catch (Exception e) {
            System.err.println("DDB signature verification could not complete (" + e.getClass().getSimpleName() + ").");
            System.exit(5);
        }
    }

    static byte[] signer(Bridge bridge) throws Exception {
        ApkVerifier.Result result = new ApkVerifier.Builder(new Slice(bridge, 0, bridge.size)).build().verify();
        List<X509Certificate> signers = result.getSignerCertificates();
        if (!result.isVerified()
                || !(result.isVerifiedUsingV2Scheme() || result.isVerifiedUsingV3Scheme() || result.isVerifiedUsingV31Scheme())
                || signers.size() != 1) {
            throw new IOException("official APK signature verification rejected member");
        }
        return MessageDigest.getInstance("SHA-256").digest(signers.get(0).getEncoded());
    }

    static byte[] signerBoth(Bridge bridge) throws Exception {
        byte[] signer = signer(bridge);
        var source = new Slice(bridge, 0, bridge.size);
        var both = new ApkVerifier.Builder(source).setMinCheckedPlatformVersion(24).build().verify();
        if (!both.isVerified() || !both.isVerifiedUsingV2Scheme() || !both.isVerifiedUsingV3Scheme()
                || both.getSignerCertificates().size() != 1
                || !MessageDigest.isEqual(signer, MessageDigest.getInstance("SHA-256")
                        .digest(both.getSignerCertificates().get(0).getEncoded())))
            throw new IOException("verified asset-only members require v2 and v3 signatures");
        return signer;
    }

    private VerifyNestedApk() { }
}
