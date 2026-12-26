import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;

/** Runs real signed admission and asset session without pretending to test the OS socket. */
public final class SignedAssetWireTest {
    private static final long LARGE = 40L * 1024 * 1024;
    private static final int CHUNK = 128 * 1024;

    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("signed asset pipe session");
    }

    private static void path(DataOutputStream req, int op, String value) throws IOException {
        byte[] name = value.getBytes(StandardCharsets.UTF_8);
        req.writeByte(op);
        req.writeShort(name.length);
        req.write(name);
    }

    private static void read(DataOutputStream req, int handle, long offset, int length) throws IOException {
        req.writeByte(2);
        req.writeInt(handle);
        req.writeLong(offset);
        req.writeInt(length);
    }

    private static void close(DataOutputStream req, int handle) throws IOException {
        req.writeByte(3);
        req.writeInt(handle);
    }

    private static DataInputStream exchange(SignedAssetService service, byte[] request) throws IOException {
        var response = new ByteArrayOutputStream();
        service.session(new DataInputStream(new ByteArrayInputStream(request)), new DataOutputStream(response));
        var input = new DataInputStream(new ByteArrayInputStream(response.toByteArray()));
        check(Arrays.equals(input.readNBytes(8), "DDBAST02".getBytes(StandardCharsets.US_ASCII)));
        return input;
    }

    private static void reject(SignedAssetService service, ByteArrayOutputStream request, String reason)
            throws IOException {
        try {
            exchange(service, request.toByteArray()).close();
            throw new AssertionError("accepted " + reason);
        } catch (IOException expected) {
            check(expected.getMessage().contains(reason));
        }
        request.reset();
    }

    public static void main(String[] args) throws Exception {
        try (var service = SignedAssetService.admit(args[0], Path.of(args[1]), args[2], args[3],
                Arrays.asList(args).subList(5, args.length))) {
            var request = new ByteArrayOutputStream();
            var out = new DataOutputStream(request);
            path(out, 4, "");
            path(out, 1, "split/only.txt");
            read(out, 1, 2, 4);
            close(out, 1);
            path(out, 1, "split/bulk.bin");
            // Store both asset ZIP layers in the test with enough data to
            // exercise separate reads; individual ranges may be short.
            for (long at = 0; at < LARGE; at += CHUNK) read(out, 2, at, CHUNK);
            read(out, 2, LARGE, 7);
            close(out, 2);
            try (var reply = exchange(service, request.toByteArray())) {
                check(reply.readInt() == 2);
                check(reply.readUnsignedShort() == 8 && new String(reply.readNBytes(8), StandardCharsets.UTF_8).equals("base.txt"));
                check(reply.readUnsignedShort() == 5 && new String(reply.readNBytes(5), StandardCharsets.UTF_8).equals("split"));
                check(reply.readInt() == 1 && reply.readLong() == 5);
                check(reply.readInt() == 3 && Arrays.equals(reply.readNBytes(3), new byte[]{68, 66, 33}));
                check(reply.readUnsignedByte() == 1);
                check(reply.readInt() == 2 && reply.readLong() == LARGE);
                MessageDigest digest = MessageDigest.getInstance("SHA-256");
                for (long at = 0; at < LARGE; at += CHUNK) {
                    int got = reply.readInt();
                    check(got == CHUNK);
                    digest.update(reply.readNBytes(got));
                }
                check(HexFormat.of().formatHex(digest.digest()).equals(args[4]));
                check(reply.readInt() == 0 && reply.readUnsignedByte() == 1 && reply.read() == -1);
            }

            request.reset();
            path(out, 5, "split");
            int stale;
            try (var reply = exchange(service, request.toByteArray())) {
                stale = reply.readInt();
                check(stale != 0);
            }
            request.reset();
            for (int op : new int[]{6, 7, 8}) {
                path(out, 5, "split");
                out.writeByte(op);
                out.writeInt(stale);
                reject(service, request, "unknown local directory handle");
            }
            path(out, 1, "base.txt");
            out.writeByte(6);
            out.writeInt(1);
            reject(service, request, "unknown local directory handle");
            path(out, 5, "../split");
            reject(service, request, "bad relative asset path");
            path(out, 1, "base.txt");
            for (int i = 0; i < 4; i++) path(out, 5, "");
            reject(service, request, "asset handle bound");
            // All permits must be returned even after protocol errors.
            for (int loop = 0; loop < 2; loop++) {
                request.reset();
                for (int i = 0; i < 4; i++) path(out, 1, "base.txt");
                // Disconnect / EOF leaves four opens; the next peer gets all
                // four back, never sharing a portable handle with the old peer.
                try (var reply = exchange(service, request.toByteArray())) {
                    for (int i = 1; i <= 4; i++) check(reply.readInt() == i && reply.readLong() == 4);
                    check(reply.read() == -1);
                }
            }
            request.reset();
            read(out, 1, 0, 1);
            try {
                exchange(service, request.toByteArray()).close();
                throw new AssertionError("stale handle accepted on new session");
            } catch (IOException expected) {
                // Old session's handle is neither inherited nor re-opened.
            }
            request.reset();
            path(out, 4, "../");
            try {
                exchange(service, request.toByteArray()).close();
                throw new AssertionError("nonrelative namespace accepted");
            } catch (IOException expected) {
                // Bad paths are never resolved on the host.
            }
        }
        System.out.println("Signed wire characterization: exact 40 MiB SHA, split-only sentinels, teardown, stale handles, path rejection");
        System.out.println("Transport bypassed by test streams; no AF_UNIX, translated AAsset or signed Activity claim");
    }
}
