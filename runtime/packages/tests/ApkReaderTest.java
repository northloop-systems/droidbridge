import ddb.testing.Check;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Map;
import java.util.Set;

final class ApkReaderTest {
    /** Answers that the real reader would never give. */
    private static final class Answers {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(bytes);

        static Answers good() throws IOException { return new Answers().header(100, 50, 0, 0); }
        Answers header(long size, long compressed, int checkpoints, int dictionaries) throws IOException {
            return text("DDBAPK01").int64(size).int64(compressed).int32(checkpoints).int32(dictionaries);
        }
        Answers text(String text) throws IOException { out.writeBytes(text); return this; }
        Answers int8(int value) throws IOException { out.writeByte(value); return this; }
        Answers int16(int value) throws IOException { out.writeShort(value); return this; }
        Answers int32(int value) throws IOException { out.writeInt(value); return this; }
        Answers int64(long value) throws IOException { out.writeLong(value); return this; }
        ApkReader connect() throws IOException { return new ApkReader(TestFiles.fakeReader(bytes.toByteArray()), Path.of("none"), "a.apk"); }
    }
    private interface Use { void of(ApkReader apk) throws Exception; }
    private static void refuses(String what, Answers answers, Use use) throws IOException {
        ApkReader apk = answers.connect();
        try {
            Check.fails(IOException.class, "the APK reader gave an invalid " + what, () -> use.of(apk));
        } finally {
            apk.kill();
        }
    }

    static void readsARealOne() throws Exception {
        byte[] data = TestFiles.base().file("assets/dir/a.txt", "hello").file("assets/b", "").make();
        for (int level : new int[] {0, 1}) {
            ApkReader apk = new ApkReader(TestFiles.READER, TestFiles.bundle(Map.of("base.apk", data), level), "base.apk");
            Check.equal((long) data.length, apk.size);
            byte[] found = new byte[data.length];
            apk.read(0, found, found.length);
            Check.equal(data, found);
            apk.read(10, found, 5);
            Check.equal(Arrays.copyOfRange(data, 10, 15), Arrays.copyOf(found, 5));
            for (int[] wrong : new int[][] {{0, 0}, {0, -1}, {-1, 1}, {data.length, 1}, {0, data.length + 1}})
                Check.fails(Exception.class, "", () -> apk.read(wrong[0], found, wrong[1]));
            Check.fails(IOException.class, "invalid read of 5", () -> apk.read(0, new byte[4], 5));
            Check.equal(0L, apk.assetOnlySize());
            Check.equal(Set.of("arm64-v8a"), apk.identity().abis());
            Check.equal(2, apk.startAssets());
            Check.equal(new String[] {"b", "dir"}, apk.list(""));
            Check.equal(null, apk.list("none"));
            Check.equal(null, apk.profile("dir"));
            Check.equal(5L, apk.profile("dir/a.txt").size());
            ApkReader.Asset asset = apk.open("dir/a.txt");
            Check.equal(5L, asset.length());
            Check.equal(3, apk.read(asset, 2, found, 9));
            Check.equal("llo", new String(found, 0, 3));
            for (int[] wrong : new int[][] {{-1, 1}, {5, 1}, {0, 0}, {0, found.length + 1}}) Check.fails(IOException.class, "invalid read of an asset", () -> apk.read(asset, wrong[0], found, wrong[1]));
            // Opening it read all of it once, to check its sum.
            Check.equal(5L, apk.replay(asset.handle()).inner());
            apk.close(asset);
            Check.fails(IOException.class, "path too long", () -> apk.list("x".repeat(1025)));
            Check.that(apk.open("b").length() == 0, "an empty one");
            apk.close();
        }
    }

    static void aReaderThatFailsIsNoticed() throws Exception {
        Path bundle = TestFiles.bundle(Map.of("a.apk", TestFiles.base().unsigned()));
        Check.fails(IOException.class, "instead of DDBAPK01", () -> new ApkReader(TestFiles.READER, bundle, "b.apk"));
        ApkReader apk = new ApkReader(TestFiles.READER, bundle, "a.apk");
        apk.startAssets();
        Check.fails(IOException.class, "instead of DDBAST01", () -> apk.startAssets());
        Check.fails(IOException.class, "", apk::close);
        ApkReader killed = new ApkReader(TestFiles.READER, bundle, "a.apk");
        killed.kill();
        Check.fails(IOException.class, "the APK reader failed", killed::close);
        Check.fails(IOException.class, "", () -> new ApkReader(Path.of("/none"), bundle, "a.apk"));
    }

    static void theSizesMustBePossible() throws Exception {
        long large = ApkReader.MAX_SIZE + 1;
        for (long[] wrong : new long[][] {{21, 1, 0, 0}, {large, 1, 0, 0}, {100, 0, 0, 0}, {100, large, 0, 0}, {100, 1, -1, 0}, {100, 1, 514, 0}, {100, 1, 0, -1}, {100, 1, 0, 17 * 1024 * 1024 + 1}})
            Check.fails(IOException.class, "invalid size of the APK", () -> new Answers().header(wrong[0], wrong[1], (int) wrong[2], (int) wrong[3]).connect());
        Check.fails(IOException.class, "instead of DDBAPK01", () -> new Answers().text("DDBAPK02").connect());
        Check.fails(EOFException.class, "", () -> new Answers().text("DDBAPK01").connect());
    }

    static void theIdentityMustBePossible() throws Exception {
        refuses("answer instead of DDBID001", Answers.good().text("DDBID002"), ApkReader::identity);
        for (int length : new int[] {7, -1, 1024 * 1024 + 1}) refuses("manifest", Answers.good().text("DDBID001").int32(length), ApkReader::identity);
        refuses("number of architectures", Answers.good().text("DDBID001").int32(8).int64(0).int8(6), ApkReader::identity);
        refuses("architecture", Answers.good().text("DDBID001").int32(8).int64(0).int8(1).int8(0), ApkReader::identity);
        refuses("architecture", Answers.good().text("DDBID001").int32(8).int64(0).int8(1).int8(17), ApkReader::identity);
        refuses("repeated architecture", Answers.good().text("DDBID001").int32(8).int64(0).int8(2).int8(1).text("x").int8(1).text("x"), ApkReader::identity);
        for (long size : new long[] {-1, ApkReader.MAX_SIZE + 1}) refuses("size of the assets", Answers.good().text("DDBROLE1").int64(size), ApkReader::assetOnlySize);
    }

    static void theAssetsMustBePossible() throws Exception {
        for (int count : new int[] {-1, 16385}) refuses("number of assets", Answers.good().text("DDBAST01").int32(count), ApkReader::startAssets);
        for (int count : new int[] {-2, 16385}) refuses("number of names", Answers.good().int32(count), apk -> apk.list(""));
        for (int size : new int[] {0, 1025}) refuses("name of an asset", Answers.good().int32(1).int16(size), apk -> apk.list(""));
        refuses("size of an asset", Answers.good().int64(-2).int64(0), apk -> apk.profile("a"));
        refuses("size of an asset", Answers.good().int64(0).int64(-1), apk -> apk.profile("a"));
        for (int handle : new int[] {0, -1}) refuses("asset", Answers.good().int32(handle), apk -> apk.open("a"));
        refuses("length of an asset", Answers.good().int32(1).int64(-1), apk -> apk.open("a"));
        ApkReader.Asset asset = new ApkReader.Asset(1, 9);
        for (int count : new int[] {0, -1, 5}) refuses("part of an asset", Answers.good().int32(count), apk -> apk.read(asset, 0, new byte[9], 4));
        refuses("amount of work", Answers.good().int64(-1).int64(0), apk -> apk.replay(0));
        refuses("amount of work", Answers.good().int64(0).int64(-1), apk -> apk.replay(0));
        refuses("answer to closing an asset", Answers.good().int8(0), apk -> apk.close(asset));
        refuses("answer that nobody asked for", Answers.good().int8(0), ApkReader::close);
    }

    static void aReaderThatHangsIsEnded() throws Exception {
        ApkReader apk = Answers.good().connect();
        Thread.currentThread().interrupt();
        Check.fails(IOException.class, "interrupted", apk::close);
        Check.that(Thread.interrupted(), "the interrupt is kept");
    }
}
