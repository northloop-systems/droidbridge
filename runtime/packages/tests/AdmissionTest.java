import ddb.testing.Check;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Random;

/** Also tests ApkSignature, which only this uses. */
final class AdmissionTest {
    private static boolean admit(Admission admission, byte[] apk, Path copy) throws IOException {
        try (ApkReader reader = new ApkReader(TestFiles.READER, TestFiles.bundle(Map.of("a.apk", apk)), "a.apk")) { return admission.admit(reader, copy); }
    }
    private static void refuses(String why, TestFiles.Apk apk) throws Exception {
        byte[] made = apk.make();
        Admission admission = new Admission(TestFiles.signer("one"));
        Check.fails(IOException.class, why, () -> admit(admission, made, null));
    }

    static void theSignatureMustBeRight() throws Exception {
        TestFiles.Apk other = TestFiles.base(), old = TestFiles.base(), two = TestFiles.base();
        other.signers.set(0, "two");
        old.version1 = true;
        old.version2 = old.version3 = false;
        two.signers.add("two");
        two.version3 = false;
        refuses("signed by someone else", other);
        // That one does not cover the whole file.
        refuses("version 2 or 3", old);
        refuses("signature is not valid", two);
        Admission admission = new Admission(TestFiles.signer("one"));
        Check.fails(IOException.class, "signature is not valid", () -> admit(admission, TestFiles.base().unsigned(), null));
        Check.fails(IOException.class, "cannot be checked", () -> admit(admission, "This is not a ZIP file at all.".getBytes(), null));
    }

    static void oneNewSignatureIsEnough() throws Exception {
        for (boolean third : new boolean[] {false, true}) {
            TestFiles.Apk apk = TestFiles.base().file("assets/a", "some text");
            apk.version2 = !third;
            apk.version3 = third;
            Check.that(!admit(new Admission(TestFiles.signer("one")), apk.make(), null), "version 3: " + third);
            everyChangedByteIsNoticed(apk.make());
        }
    }

    static void everyChangedByteIsNoticed() throws Exception { everyChangedByteIsNoticed(TestFiles.base().file("assets/a", "some text").make()); }
    private static void everyChangedByteIsNoticed(byte[] good) throws Exception {
        Admission admission = new Admission(TestFiles.signer("one"));
        // Android does not check the padding inside the block with the signatures, which only it reads.
        ByteBuffer little = ByteBuffer.wrap(good).order(ByteOrder.LITTLE_ENDIAN);
        int directory = little.getInt(good.length - 6), block = directory - (int) little.getLong(directory - 24) - 8;
        for (int at = 0; at < good.length; at += 60) {
            if (at >= block && at < directory) continue;
            byte[] bad = good.clone();
            bad[at] ^= 1;
            int changed = at;
            try {
                admit(admission, bad, null);
            } catch (IOException refused) {
                continue;
            }
            throw new AssertionError("a change at " + changed + " of " + good.length + " was not noticed");
        }
    }

    static void takesTheAppsApks() throws Exception {
        byte[] base = TestFiles.base().file("assets/a", "text").make();
        Admission admission = new Admission(TestFiles.signer("one"));
        Path copy = TestFiles.folder().resolve("copy");
        Files.createFile(copy);
        Check.that(!admit(admission, base, copy), "the base is more than assets");
        Check.equal(base, Files.readAllBytes(copy));
        Files.delete(copy);
        Check.that(admit(admission, TestFiles.split("assets").file("assets/b", "text").make(), copy), "only assets");
        Check.that(!Files.exists(copy), "those are not copied");
        Check.equal("assets", admission.last().split());
        Check.that(!admit(admission, TestFiles.split("config.en").file("res/a.xml", "text").make(), null), "resources");
        admission.finish(TestFiles.PACKAGE);
        Check.fails(IOException.class, "another package", () -> admission.finish("other.app"));
    }

    static void refusesOtherKindsOfApk() throws Exception {
        Admission first = new Admission(TestFiles.signer("one"));
        Check.fails(IOException.class, "this kind of split", () -> admit(first, TestFiles.split("a").make(), null));
        TestFiles.Apk feature = TestFiles.split("a").file("classes.dex", "code"), assets = TestFiles.split("b").file("assets/a", "text"), config = TestFiles.split("c").file("res/a", "a");
        feature.manifest.flag("isFeatureSplit", 0x0101055b, true);
        assets.manifest.flag("isFeatureSplit", 0x0101055b, true);
        config.manifest.plain("configForSplit", "a");
        for (TestFiles.Apk wrong : List.of(feature, assets, config, TestFiles.base())) {
            Admission admission = new Admission(TestFiles.signer("one"));
            admit(admission, TestFiles.base().make(), null);
            byte[] made = wrong.make();
            Check.fails(IOException.class, "this kind of split", () -> admit(admission, made, null));
        }
    }

    static void sizesHaveLimits() throws Exception {
        byte[] header = ByteBuffer.allocate(32).put("DDBAPK01".getBytes()).putLong(Admission.MAX_APK + 1).putLong(1).putInt(0).putInt(0).array();
        ApkReader apk = new ApkReader(TestFiles.fakeReader(header), Path.of("none"), "a.apk");
        Check.fails(IOException.class, "the APK is too large", () -> new Admission("0".repeat(64)).admit(apk, null));
        apk.kill();
    }

    static void theSignerIsAHash() {
        for (String wrong : new String[] {"", "0".repeat(63), "0".repeat(65), "A".repeat(64), "g".repeat(64)})
            Check.fails(IOException.class, "invalid signer", () -> new Admission(wrong));
    }

    static void onlyTheLaunchersOwnBundleIsTaken() throws Exception {
        Path bundle = TestFiles.bundle(Map.of("a.apk", new byte[] {1}));
        Admission.checkBundle(bundle, List.of("a.apk", "b-1.2_c.apk"));
        for (List<String> wrong : List.of(List.<String>of(), List.of("a.apk", "a.apk"), List.of("a.zip"), List.of("a/b.apk"), List.of("x".repeat(129) + ".apk"),
                List.of("1.apk", "2.apk", "3.apk", "4.apk", "5.apk", "6.apk", "7.apk", "8.apk", "9.apk")))
            Check.fails(IOException.class, "repeated or invalid APKs", () -> Admission.checkBundle(bundle, wrong));
        Path link = bundle.resolveSibling("link");
        Files.createSymbolicLink(link, bundle);
        Check.fails(IOException.class, "cannot be changed", () -> Admission.checkBundle(link, List.of("a.apk")));
        Files.setPosixFilePermissions(bundle.getParent(), PosixFilePermissions.fromString("rwxr-x---"));
        Check.fails(IOException.class, "private folder", () -> Admission.checkBundle(bundle, List.of("a.apk")));
        Files.setPosixFilePermissions(bundle.getParent(), Admission.OWN_FOLDER);
        Files.setPosixFilePermissions(bundle, Admission.OWN_FILE);
        Check.fails(IOException.class, "cannot be changed", () -> Admission.checkBundle(bundle, List.of("a.apk")));
    }

    static void aPartOfAnApkIsReadWhenNeeded() throws Exception {
        byte[] noise = new byte[300_000];
        new Random(1).nextBytes(noise);
        byte[] large = TestFiles.zip(Map.of("a", noise), 1);
        Check.that(large.length > 2 * ApkReader.CHUNK, "it takes several reads");
        try (ApkReader apk = new ApkReader(TestFiles.READER, TestFiles.bundle(Map.of("a.apk", large)), "a.apk")) {
            ApkSignature.Part part = (ApkSignature.Part) new ApkSignature.Part(apk, 0, apk.size).slice(5, large.length - 10);
            byte[] found = new byte[large.length - 10];
            part.getByteBuffer(0, found.length).get(found);
            Check.equal(Arrays.copyOfRange(large, 5, large.length - 5), found);
            Check.fails(IndexOutOfBoundsException.class, "", () -> part.slice(1, part.size()));
            Check.fails(IndexOutOfBoundsException.class, "", () -> part.getByteBuffer(part.size(), 1));
            Check.fails(IOException.class, "too large", () -> part.getByteBuffer(0, 16 * 1024 * 1024 + 1));
        }
    }
}
