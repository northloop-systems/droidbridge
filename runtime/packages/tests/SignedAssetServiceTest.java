import ddb.testing.Check;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;

/** Also tests AssetCatalog and AssetSession, with real APKs and their real reader. */
final class SignedAssetServiceTest {
    private static SignedAssetService serve(TestFiles.Apk... apks) throws Exception {
        Map<String, byte[]> made = new LinkedHashMap<>();
        for (TestFiles.Apk apk : apks) made.put(made.size() + ".apk", apk.make());
        return new SignedAssetService(TestFiles.READER, TestFiles.bundle(made), TestFiles.PACKAGE, TestFiles.signer("one"), List.copyOf(made.keySet()));
    }
    private static TestFiles.Apk[] app() throws IOException {
        return new TestFiles.Apk[] {TestFiles.base().file("assets/a.txt", "hello").file("assets/dir/one", "1").file("assets/dir/two", "22").file("assets/dir/deep/x", "x").file("res/b", "no asset"),
                TestFiles.split("pack").file("assets/dir/three", "333").file("assets/z\u00e9", "")};
    }

    /** What the app asks, all at once. */
    private static final class Requests {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(bytes);

        Requests path(int request, String path) throws IOException {
            byte[] name = path.getBytes(StandardCharsets.UTF_8);
            out.writeByte(request);
            out.writeShort(name.length);
            out.write(name);
            return this;
        }
        Requests open(String path) throws IOException { return path(1, path); }
        Requests list(String path) throws IOException { return path(4, path); }
        Requests openFolder(String path) throws IOException { return path(5, path); }
        Requests read(int handle, long offset, int count) throws IOException {
            out.writeByte(2);
            out.writeInt(handle);
            out.writeLong(offset);
            out.writeInt(count);
            return this;
        }
        /** 3 closes a file, and 6 to 8 are the next of a folder, its beginning and its end. */
        Requests with(int request, int handle) throws IOException {
            out.writeByte(request);
            out.writeInt(handle);
            return this;
        }
        Requests end() throws IOException { return raw(0); }
        Requests raw(int... all) throws IOException {
            for (int one : all) out.writeByte(one);
            return this;
        }
        DataInputStream ask(SignedAssetService service) throws IOException {
            ByteArrayOutputStream answers = new ByteArrayOutputStream();
            service.session(new ByteArrayInputStream(bytes.toByteArray()), answers);
            return answers(answers.toByteArray());
        }
        void fails(SignedAssetService service, String why) { Check.fails(IOException.class, why, () -> ask(service)); }
    }
    private static DataInputStream answers(byte[] answers) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(answers));
        Check.equal("DDBAST02", new String(in.readNBytes(8), StandardCharsets.US_ASCII));
        return in;
    }
    private static String name(DataInputStream in) throws IOException { return new String(in.readNBytes(in.readUnsignedShort()), StandardCharsets.UTF_8); }
    private static List<String> names(DataInputStream in) throws IOException {
        List<String> all = new ArrayList<>();
        for (int left = in.readInt(); left > 0; left--) all.add(name(in));
        return all;
    }

    static void givesTheAssetsOfAllApks() throws Exception {
        try (SignedAssetService service = serve(app())) {
            DataInputStream in = new Requests().list("").list("dir").list("none").list("a.txt").open("a.txt").read(1, 1, 100).read(1, 5, 1).read(1, 0, 0).open("none").open("dir")
                    .open("dir/three").read(2, 0, 2).with(3, 1).open("z\u00e9").read(3, 0, 9).end().ask(service);
            Check.equal(List.of("a.txt", "dir", "z\u00e9"), names(in));
            Check.equal(List.of("deep", "one", "three", "two"), names(in));
            Check.equal(-1, in.readInt());
            Check.equal(-1, in.readInt());
            Check.that(in.readInt() == 1 && in.readLong() == 5, "the first is open");
            Check.equal("ello", new String(in.readNBytes(in.readInt())));
            Check.that(in.readInt() == 0 && in.readInt() == 0, "nothing at the end, and nothing for nothing");
            Check.that(in.readInt() == 0 && in.readInt() == 0, "neither of these is a file");
            Check.that(in.readInt() == 2 && in.readLong() == 3, "the one from the other APK");
            Check.equal("33", new String(in.readNBytes(in.readInt())));
            Check.equal(1, in.read());
            Check.that(in.readInt() == 3 && in.readLong() == 0 && in.readInt() == 0, "an empty one");
            Check.that(in.read() == 1 && in.read() == -1, "that was all");
        }
    }

    static void goesThroughTheFilesOfAFolder() throws Exception {
        try (SignedAssetService service = serve(app())) {
            int handle = 1 << 30;
            DataInputStream in = new Requests().openFolder("dir").with(6, handle).with(6, handle).with(7, handle).with(6, handle).with(6, handle).with(6, handle).with(6, handle)
                    .with(8, handle).openFolder("a.txt").openFolder("").with(6, handle + 1).with(6, handle + 1).with(6, handle + 1).end().ask(service);
            Check.equal(handle, in.readInt());
            Check.equal(List.of("one", "three"), List.of(name(in), name(in)));
            Check.equal(1, in.read());
            Check.equal(List.of("one", "three", "two", ""), List.of(name(in), name(in), name(in), name(in)));
            Check.that(in.read() == 1 && in.readInt() == 0 && in.readInt() == handle + 1, "a file is no folder");
            Check.equal(List.of("a.txt", "z\u00e9", ""), List.of(name(in), name(in), name(in)));
        }
    }

    static void largeAssetsComeInParts() throws Exception {
        byte[] noise = new byte[5_000_000], again = new byte[3_000_000];
        new Random(1).nextBytes(noise);
        try (SignedAssetService service = serve(TestFiles.base().file("assets/noise", noise).file("assets/zeros", again))) {
            Requests requests = new Requests().open("noise").open("zeros");
            int part = AssetCatalog.CHUNK;
            // From the end to the beginning, so that much has to be decompressed again.
            for (int at = (noise.length - 1) / part * part; at >= 0; at -= part) requests.read(1, at, part);
            DataInputStream in = requests.read(2, 0, part).end().ask(service);
            in.readNBytes(24);
            for (int at = (noise.length - 1) / part * part; at >= 0; at -= part) {
                int count = in.readInt();
                Check.that(count >= 1 && count <= Math.min(part, noise.length - at), "at least one byte");
                Check.equal(Arrays.copyOfRange(noise, at, at + count), in.readNBytes(count));
            }
            Check.that(in.readInt() >= 1, "and one of the other");
        }
    }

    static void theFirstMistakeIsTheEnd() throws Exception {
        try (SignedAssetService service = serve(app())) {
            new Requests().raw(9).fails(service, "unknown request");
            for (String path : new String[] {"/a", "a/", "a//b", "..", "a/./b", "a\\b", "a:b", "a\nb", "a/".repeat(32) + "a"}) new Requests().open(path).fails(service, "invalid asset path");
            new Requests().open("x".repeat(1018)).fails(service, "asset path too long");
            new Requests().raw(1, 0, 1, 0xff).fails(service, "");
            Check.fails(EOFException.class, "", () -> new Requests().raw(1, 0, 5, 'a').ask(service));
            new Requests().read(1, 0, 1).fails(service, "the asset is not open");
            new Requests().open("a.txt").with(3, 1).with(3, 1).fails(service, "the asset is not open");
            new Requests().with(6, 1 << 30).fails(service, "folder of assets is not open");
            new Requests().open("a.txt").with(8, 1).fails(service, "folder of assets is not open");
            for (long[] wrong : new long[][] {{-1, 1}, {6, 1}, {0, -1}, {0, AssetCatalog.CHUNK + 1}}) new Requests().open("a.txt").read(1, wrong[0], (int) wrong[1]).fails(service, "outside of the asset");
            new Requests().list("").fails(service, "without a word");
            // One that never asks may go, and after all of that there are still places for new ones.
            Check.equal(-1, new Requests().ask(service).read());
            new Requests().open("a.txt").open("a.txt").openFolder("").open("a.txt").end().ask(service);
            new Requests().open("a.txt").open("a.txt").openFolder("").open("a.txt").open("a.txt").fails(service, "too many open assets");
            new Requests().open("a.txt").open("a.txt").openFolder("").open("a.txt").openFolder("").fails(service, "too many open assets");
        }
    }

    static void nothingIsLeftAfterTheEnd() throws Exception {
        SignedAssetService service = serve(app());
        service.close();
        service.close();
        new Requests().end().fails(service, "too much work");
    }

    static void theApksMustFitTogether() throws Exception {
        Check.fails(IOException.class, "the same asset in two APKs", () -> serve(app()[0], TestFiles.split("pack").file("assets/a.txt", "again")));
        Check.fails(IOException.class, "the same asset in two APKs", () -> serve(app()[0], TestFiles.split("pack").file("assets/dir", "a file")));
        Check.fails(IOException.class, "a file and a folder", () -> serve(TestFiles.base().file("assets/dir", "a file"), TestFiles.split("pack").file("assets/dir/one", "1")));
        Check.fails(IOException.class, "another package", () -> serve(app()[0], new TestFiles.Apk("other.app", "a").file("assets/b", "b")));
        Check.fails(IOException.class, "too many assets in one folder", () -> {
            TestFiles.Apk many = TestFiles.base();
            for (int i = 0; i < 1000; i++) many.file("assets/" + "x".repeat(150) + i, "");
            serve(many);
        });
    }

    static void theArgumentsMustBeRight() {
        Check.fails(IllegalArgumentException.class, "Usage", () -> SignedAssetService.main(new String[] {"a", "b", "c", "d"}));
    }

    /** Runs it as the launcher does, with these pipes. */
    private static Process start(Path folder, String pipes) throws Exception {
        Path bundle = TestFiles.bundle(Map.of("base.apk", app()[0].make()));
        return new ProcessBuilder("bash", "-c", "cd \"$1\"; shift; exec \"$@\" " + pipes, "bash", folder.toString(), Path.of(System.getProperty("java.home"), "bin/java").toString(), "-Xmx128m",
                "-cp", System.getProperty("ddb.classes"), "SignedAssetService", TestFiles.READER.toString(), bundle.toString(), TestFiles.PACKAGE, TestFiles.signer("one"), "base.apk")
                .redirectError(folder.resolve("errors").toFile()).start();
    }
    static void servesBothSidesOverPipes() throws Exception {
        Path folder = TestFiles.folder();
        Files.write(folder.resolve("java"), new Requests().open("a.txt").read(1, 0, 5).end().bytes.toByteArray());
        Files.write(folder.resolve("native"), new Requests().list("dir").end().bytes.toByteArray());
        Process service = start(folder, "3< <(cat java) 4> >(cat > java.out) 5< <(cat native) 6> >(cat > native.out)");
        byte[] ready = service.getInputStream().readNBytes(SignedAssetService.READY.length() + 1);
        Check.equal(SignedAssetService.READY + "\n", new String(ready) + (ready.length == 0 ? Files.readString(folder.resolve("errors")) : ""));
        service.getOutputStream().close();
        Check.equal(0, service.waitFor());
        Check.await(() -> size(folder.resolve("java.out")) == 8 + 12 + 9 + 1 && size(folder.resolve("native.out")) == 8 + 4 + 6 + 5 + 5 + 1, "both were answered");
        DataInputStream in = answers(Files.readAllBytes(folder.resolve("java.out")));
        in.readNBytes(12);
        Check.equal("hello", new String(in.readNBytes(in.readInt())));
        Check.equal(List.of("deep", "one", "two"), names(answers(Files.readAllBytes(folder.resolve("native.out")))));
    }
    private static long size(Path file) {
        try {
            return Files.size(file);
        } catch (IOException missing) {
            return -1;
        }
    }

    private static void ends(String why, String pipes, String input) throws Exception {
        Path folder = TestFiles.folder();
        Process service = start(folder, pipes);
        try (var in = service.getOutputStream()) { in.write(input.getBytes()); } catch (IOException gone) { /* It ended already. */ }
        Check.that(service.waitFor() != 0, "it failed");
        String errors = Files.readString(folder.resolve("errors"));
        Check.that(errors.contains(why), why + " in " + errors);
    }
    static void theLauncherMustGiveRightPipes() throws Exception {
        String quiet = "3< <(printf '\\0') 4> >(cat > /dev/null) 5< <(printf '\\0') ";
        ends("four different pipes", quiet + "6> /dev/null", "");
        ends("four different pipes", quiet + "6>&4", "");
        ends("takes no input", quiet + "6> >(cat > /dev/null)", "x");
        ends("unknown request", "3< <(printf '\\11') 4> >(cat > /dev/null) 5< <(printf '\\0') 6> >(cat > /dev/null)", "");
    }
}
