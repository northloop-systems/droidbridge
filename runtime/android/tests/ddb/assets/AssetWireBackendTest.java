package ddb.assets;

import ddb.assets.AssetBackend.AssetFile;
import ddb.testing.Check;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;

final class AssetWireBackendTest {
    /** What the service would say, and what it was asked. */
    private static final class Service {
        private final ByteArrayOutputStream answers = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(answers);
        final ByteArrayOutputStream asked = new ByteArrayOutputStream();
        int closed;

        Service() throws IOException { out.writeBytes("DDBAST02"); }
        Service int8(int value) throws IOException { out.writeByte(value); return this; }
        Service int32(int value) throws IOException { out.writeInt(value); return this; }
        Service int64(long value) throws IOException { out.writeLong(value); return this; }
        Service bytes(String text) throws IOException { out.writeBytes(text); return this; }
        Service names(String... names) throws IOException {
            out.writeInt(names.length);
            for (String name : names) {
                byte[] bytes = name.getBytes(StandardCharsets.UTF_8);
                out.writeShort(bytes.length);
                out.write(bytes);
            }
            return this;
        }
        AssetWireBackend connect() throws IOException {
            return new AssetWireBackend(new ByteArrayInputStream(answers.toByteArray()), asked, () -> closed++);
        }
        String asked() { return asked.toString(StandardCharsets.ISO_8859_1); }
    }

    static void asksAndReads() throws Exception {
        Service service = new Service().int32(7).int64(5).int32(3).bytes("abc").int32(2).bytes("de").int8(1).int8(1);
        AssetWireBackend backend = service.connect();
        AssetFile file = backend.open("a/b");
        Check.equal(5L, file.length());
        byte[] found = new byte[8];
        Check.equal(0, file.readAt(0, found, 0, 0));
        Check.equal(3, file.readAt(0, found, 1, 5));
        Check.equal(2, file.readAt(3, found, 4, 2));
        Check.equal("\0abcde\0\0", new String(found, StandardCharsets.US_ASCII));
        Check.equal(-1, file.readAt(5, found, 0, 1));
        file.close();
        file.close();
        Check.fails(IOException.class, "handle is closed", file::length);
        backend.close();
        backend.close();
        Check.equal("\1\0\3a/b" + "\2\0\0\0\7\0\0\0\0\0\0\0\0\0\0\0\5" + "\2\0\0\0\7\0\0\0\0\0\0\0\3\0\0\0\2" + "\3\0\0\0\7" + "\0", service.asked());
        Check.equal(1, service.closed);
        Check.fails(IOException.class, "backend is closed", () -> backend.open("a"));
        Check.fails(IOException.class, "backend is closed", () -> backend.list(""));
    }

    static void whatIsMissingIsNoFailure() throws Exception {
        Service service = new Service().int32(0).int32(-1).names("a", "b\u00e9").names();
        AssetWireBackend backend = service.connect();
        Check.fails(FileNotFoundException.class, "asset does not exist", () -> backend.open("a"));
        Check.fails(FileNotFoundException.class, "directory does not exist", () -> backend.list("a"));
        Check.equal(new String[] {"a", "b\u00e9"}, backend.list(""));
        Check.equal(new String[0], backend.list("empty"));
        Check.equal(0, service.closed);
    }

    static void wrongPathsAreNotAskedFor() throws Exception {
        Service service = new Service();
        AssetWireBackend backend = service.connect();
        for (String wrong : new String[] {null, "", "/a", "a/", "a//b", ".", "a/..", "a\\b", "a:b", "a\nb", "x".repeat(1018), "a/".repeat(32) + "a", "\ud800"})
            Check.fails(IOException.class, "", () -> backend.open(wrong));
        Check.fails(IOException.class, "invalid", () -> backend.list(null));
        Check.equal("", service.asked());
        Check.equal(0, service.closed);
    }

    private static void ends(Class<? extends IOException> type, String message, Service service, Check.Action action, AssetWireBackend backend) {
        Check.fails(type, message, action);
        Check.equal(1, service.closed);
        Check.fails(IOException.class, "backend is closed", () -> backend.open("a"));
    }

    static void aWrongAnswerIsTheEnd() throws Exception {
        for (Service service : List.of(new Service().int32(-1), new Service().int32(1).int64(-1), new Service().int32(1).int64((256L << 20) + 1))) {
            AssetWireBackend backend = service.connect();
            ends(IOException.class, "invalid asset", service, () -> backend.open("a"), backend);
        }
        for (Service service : List.of(new Service().int32(-2), new Service().int32(16385), new Service().names(""), new Service().names("x".repeat(1018)),
                new Service().names("b", "a"), new Service().names("a", "a"), new Service().names("a/b"), new Service().names(".."))) {
            AssetWireBackend backend = service.connect();
            ends(IOException.class, "", service, () -> backend.list(""), backend);
        }
        String[] many = new String[200];
        for (int i = 0; i < many.length; i++) many[i] = String.format("%03d", i) + "x".repeat(1000);
        Service large = new Service().names(many);
        AssetWireBackend tooMuch = large.connect();
        ends(IOException.class, "invalid asset list length", large, () -> tooMuch.list(""), tooMuch);
        Service text = new Service().int32(1).int8(0).int8(1).int8(0xff);
        AssetWireBackend odd = text.connect();
        ends(CharacterCodingException.class, "", text, () -> odd.list(""), odd);
        Service cut = new Service().int8(0);
        AssetWireBackend short1 = cut.connect();
        ends(EOFException.class, "", cut, () -> short1.open("a"), short1);
    }

    static void aWrongPartIsTheEnd() throws Exception {
        for (int count : new int[] {0, -1, 4}) {
            Service service = new Service().int32(1).int64(3).int32(count).bytes("abcd");
            AssetWireBackend backend = service.connect();
            AssetFile file = backend.open("a");
            ends(IOException.class, "invalid asset range response", service, () -> file.readAt(0, new byte[9], 0, 9), backend);
            Check.fails(IOException.class, "backend is closed", file::length);
            file.close();
        }
        Service service = new Service().int32(1).int64(3).int8(2);
        AssetWireBackend backend = service.connect();
        AssetFile file = backend.open("a");
        for (long[] wrong : new long[][] {{-1, 0, 1}, {4, 0, 1}, {0, -1, 1}, {0, 3, 1}, {0, 0, 3}, {0, 0, -1}})
            Check.fails(IOException.class, "invalid asset range", () -> file.readAt(wrong[0], new byte[2], (int) wrong[1], (int) wrong[2]));
        Check.fails(IOException.class, "invalid asset range", () -> file.readAt(0, null, 0, 0));
        Check.fails(IOException.class, "invalid asset range", () -> file.readAt(0, new byte[200_000], 0, AssetBackend.MAX_READ_BYTES + 1));
        ends(IOException.class, "failed to release", service, file::close, backend);
    }

    static void theServiceMustAgreeToBeginAndEnd() throws Exception {
        for (String mark : new String[] {"", "DDBAST0", "DDBAST01"})
            Check.fails(IOException.class, "did not admit", () -> new AssetWireBackend(new ByteArrayInputStream(mark.getBytes(StandardCharsets.US_ASCII)), new ByteArrayOutputStream(), () -> { }));
        Service service = new Service().int8(0);
        Check.fails(IOException.class, "did not revoke", service.connect()::close);
        Check.equal(1, service.closed);
        AssetWireBackend failing = new AssetWireBackend(new ByteArrayInputStream("DDBAST02".getBytes(StandardCharsets.US_ASCII)), new ByteArrayOutputStream(),
                () -> { throw new IOException("channel"); });
        Check.equal("channel", Check.fails(EOFException.class, "", () -> failing.open("a")).getSuppressed()[0].getMessage());
    }

    /** Runs PipeClient with these pipes. */
    private static String client(String pipes) throws Exception {
        String classes = System.getProperty("ddb.classes");
        Process process = new ProcessBuilder("bash", "-c", "exec \"$@\" " + pipes, "bash", Path.of(System.getProperty("java.home"), "bin/java").toString(),
                "-Xmx64m", "-cp", classes, "ddb.assets.PipeClient").redirectErrorStream(true).start();
        process.getOutputStream().close();
        String output = new String(process.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
        process.waitFor();
        return output;
    }
    static void takesThePipesOfTheLauncher() throws Exception {
        Check.equal("connected\none inherited asset client per JVM\nended\n", client("3> >(cat > /dev/null) 4< <(printf 'DDBAST02\\1')"));
        Check.equal("asset service did not admit the inherited client\n", client("3> >(cat > /dev/null) 4< <(printf 'other')"));
        Check.equal("inherited asset endpoint is not an anonymous pipe\n", client("3> /dev/null 4< <(printf 'DDBAST02')"));
        Check.equal("inherited asset directions alias the same pipe\n", client("4< <(sleep 5) 3>&4"));
    }
}
