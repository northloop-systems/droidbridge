import ddb.testing.Check;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

final class ApkSignTest {
    private static String run(String... arguments) throws Exception {
        PrintStream before = System.out;
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        System.setOut(new PrintStream(output, true));
        try {
            ApkSign.main(arguments);
        } finally {
            System.setOut(before);
        }
        return output.toString(StandardCharsets.UTF_8).strip();
    }
    private static String signer(TestFiles.Apk apk) throws Exception { return signer(apk.make()); }
    private static String signer(byte[] apk) throws Exception { return run("signer", Files.write(TestFiles.folder().resolve("a.apk"), apk).toString()); }

    static void saysWhoSignedIt() throws Exception {
        TestFiles.Apk only3 = TestFiles.base(), two = TestFiles.base(), only1 = TestFiles.base();
        Check.equal(TestFiles.signer("one"), signer(TestFiles.base()));
        two.signers.add("two");
        two.version3 = false;
        Check.equal("several", signer(two));
        only3.version2 = false;
        Check.equal(TestFiles.signer("one"), signer(only3));
        only1.version1 = true;
        only1.version2 = only1.version3 = false;
        Check.equal("old", signer(only1));
        Check.equal("changed", signer(TestFiles.base().unsigned()));
        byte[] changed = TestFiles.base().make();
        changed[50] ^= 1;
        Check.equal("changed", signer(changed));
    }

    static void signsAgainForDroidBridge() throws Exception {
        Path folder = TestFiles.folder(), one = folder.resolve("one.apk"), two = folder.resolve("two.apk");
        Files.write(one, TestFiles.base().make());
        Files.write(two, TestFiles.split("assets").file("assets/a", "text").unsigned());
        run("sign", TestFiles.keys("rsa").toString(), new String(TestFiles.PASSWORD), "key", one.toString(), two.toString());
        for (Path apk : new Path[] {one, two}) Check.equal(TestFiles.signer("rsa"), run("signer", apk.toString()));
        try (var files = Files.list(folder)) { Check.equal(2L, files.count()); }
        // Those are good enough for the check before the start, and still have what they had.
        Admission admission = new Admission(TestFiles.signer("rsa"));
        Path bundle = TestFiles.bundle(Map.of("one.apk", Files.readAllBytes(one), "two.apk", Files.readAllBytes(two)));
        for (String name : new String[] {"one.apk", "two.apk"})
            try (ApkReader apk = new ApkReader(TestFiles.READER, bundle, name)) { Check.equal(name.equals("two.apk"), admission.admit(apk, null)); }
        admission.finish(TestFiles.PACKAGE);
    }

    static void knowsOnlyTheseCommands() {
        for (String[] wrong : new String[][] {{}, {"signer"}, {"signer", "a", "b"}, {"sign", "a", "b", "c"}, {"other", "a"}})
            Check.fails(IllegalArgumentException.class, "usage", () -> ApkSign.main(wrong));
    }
}
