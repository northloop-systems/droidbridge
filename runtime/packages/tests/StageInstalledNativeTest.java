import ddb.testing.Check;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

final class StageInstalledNativeTest {
    private static final String ARM = "lib/arm64-v8a/";
    private static final List<String> NONE = List.of();

    private static byte[] library(String... needed) { return TestFiles.library(List.of(needed), null, null); }
    private static byte[] beside(String... needed) { return TestFiles.library(List.of(needed), null, "$ORIGIN"); }
    private static TestFiles.Apk base() throws IOException { return new TestFiles.Apk(TestFiles.PACKAGE, null); }

    private static Path stage() throws IOException {
        Path stage = TestFiles.folder().resolve("stage");
        return Files.createDirectory(stage, PosixFilePermissions.asFileAttribute(Admission.OWN_FOLDER));
    }
    private static Set<String> put(Path stage, Set<String> dynamic, TestFiles.Apk... apks) throws Exception {
        Map<String, byte[]> made = new LinkedHashMap<>();
        for (TestFiles.Apk apk : apks) made.put(made.size() + ".apk", apk.make());
        return StageInstalledNative.stage(TestFiles.READER, TestFiles.bundle(made), TestFiles.PACKAGE, TestFiles.signer("one"), "libgame.so", dynamic, stage, List.copyOf(made.keySet()));
    }
    private static List<String> names(Path folder) throws IOException {
        try (var files = Files.list(folder)) { return files.map(file -> file.getFileName().toString()).sorted().toList(); }
    }
    private static void refuses(String why, Set<String> dynamic, TestFiles.Apk... apks) throws Exception {
        Path stage = stage();
        Check.fails(IOException.class, why, () -> put(stage, dynamic, apks));
        Check.equal(NONE, names(stage));
        Check.equal(List.of("stage"), names(stage.getParent()));
    }
    private static void refuses(String why, TestFiles.Apk... apks) throws Exception { refuses(why, Set.of(), apks); }

    static void putsTheLibrariesThere() throws Exception {
        Path stage = stage();
        byte[] game = beside("libengine.so", "liblog.so", "libc.so"), engine = library("libz.so", "libm.so");
        TestFiles.Apk split = TestFiles.split("config.arm64_v8a").file(ARM + "libengine.so", engine);
        Check.equal(Set.of("liblog.so", "libz.so"), put(stage, Set.of(), base().file(ARM + "libgame.so", game).file("classes.dex", "code"), split,
                TestFiles.split("assets").file("assets/a", "text")));
        Check.equal(List.of("libengine.so", "libgame.so"), names(stage));
        Check.equal(engine, Files.readAllBytes(stage.resolve("libengine.so")));
        Check.equal(Admission.READ_ONLY, Files.getPosixFilePermissions(stage.resolve("libgame.so")));
        Check.equal(List.of("stage"), names(stage.getParent()));
        Check.fails(IOException.class, "must be empty", () -> put(stage, Set.of(), base().file(ARM + "libgame.so", game)));
    }

    static void thoseForOtherProcessorsAreLeftOut() throws Exception {
        Path stage = stage();
        byte[] game = library(), other = library();
        other[18] = 62; // The number of x86-64.
        put(stage, Set.of(), base().file("lib/x86_64/libgame.so", other).file(ARM + "libgame.so", game).file("lib/x86_64/libmore.so", other));
        Check.equal(List.of("libgame.so"), names(stage));
        Check.equal(game, Files.readAllBytes(stage.resolve("libgame.so")));
        refuses("not for arm64-v8a", base().file("lib/x86_64/libgame.so", other));
    }

    static void someAreOpenedByName() throws Exception {
        Path stage = stage();
        put(stage, Set.of("libplugin.so"), base().file(ARM + "libgame.so", library()).file(ARM + "libplugin.so", library("libgame.so")));
        Check.equal(List.of("libgame.so", "libplugin.so"), names(stage));
    }

    static void eachMustBeNeededAndThere() throws Exception {
        Path stage = stage();
        put(stage, Set.of(), base().file(ARM + "libgame.so", library()).file(ARM + "libother.so", library("libunknown.so")));
        Check.equal(List.of("libgame.so", "libother.so"), names(stage));
        refuses("the app has no library libgame.so", base().file(ARM + "libother.so", library()));
        refuses("missing library libother.so, which libgame.so needs", base().file(ARM + "libgame.so", library("libother.so")));
        refuses("unsupported or missing library libvulkan.so", base().file(ARM + "libgame.so", library("libvulkan.so")));
        refuses("does not say where liba.so is", base().file(ARM + "libgame.so", library("liba.so")).file(ARM + "liba.so", library()));
        refuses("need each other", base().file(ARM + "libgame.so", beside("liba.so")).file(ARM + "liba.so", beside("libgame.so")));
    }

    static void refusesOddLibraries() throws Exception {
        refuses("another name", base().file(ARM + "libgame.so", TestFiles.library(NONE, "libother.so", null)));
        refuses("invalid library name libc.so", base().file(ARM + "libc.so", library()));
        refuses("invalid library name libddb_admitted_module.so", base().file(ARM + "libddb_admitted_module.so", library()));
        refuses("invalid library name notes.txt", base().file(ARM + "libgame.so", library()).file(ARM + "notes.txt", "text"));
        refuses("unknown architecture", base().file("lib/other.txt", "text"));
        refuses("repeated, too many", base().file(ARM + "libgame.so", library()), TestFiles.split("a").file(ARM + "libgame.so", library()));
        TestFiles.Apk many = base();
        for (int i = 0; i < 33; i++) many.file(ARM + "liba" + i + ".so", library());
        refuses("too many", many);
        refuses("ARM64 library: no names", base().file(ARM + "libgame.so", TestFiles.library(List.of(new long[] {5, 1}, new long[] {0, 0}), new byte[] {0})));
    }

    static void theAppMustBeRight() throws Exception {
        TestFiles.Apk stranger = base().file(ARM + "libgame.so", library());
        stranger.signers.set(0, "two");
        refuses("signed by someone else", stranger);
        refuses("another package", base().file(ARM + "libgame.so", library()), new TestFiles.Apk("other.app", "a").file("assets/a", "text"));
    }

    static void theArgumentsMustBeRight() throws Exception {
        Path stage = stage();
        String signer = "0".repeat(64);
        Path bundle = TestFiles.bundle(Map.of("a.apk", new byte[] {1}));
        for (String name : new String[] {"game", "libc.so", "libvulkan.so", "liblog.so", "libddb_admitted_module.so", "../liba.so"})
            Check.fails(IOException.class, "invalid library name", () -> StageInstalledNative.stage(TestFiles.READER, bundle, "a.b", signer, name, Set.of(), stage, List.of("a.apk")));
        Check.fails(IOException.class, "repeated or too many", () -> StageInstalledNative.stage(TestFiles.READER, bundle, "a.b", signer, "liba.so", Set.of("liba.so"), stage, List.of("a.apk")));
        Files.setPosixFilePermissions(stage, PosixFilePermissions.fromString("rwxr-xr-x"));
        Check.fails(IOException.class, "private folder", () -> StageInstalledNative.stage(TestFiles.READER, bundle, "a.b", signer, "liba.so", Set.of(), stage, List.of("a.apk")));
        Check.fails(IllegalArgumentException.class, "Usage", () -> StageInstalledNative.main(new String[] {"--dynamic-module=liba.so", "a", "b", "c", "d", "e", "f"}));
        Check.fails(IOException.class, "repeated library", () -> StageInstalledNative.main(new String[] {"--dynamic-module=liba.so", "--dynamic-module=liba.so"}));
    }

    static void saysWhatIsNeeded() throws Exception {
        Path stage = stage(), bundle = TestFiles.bundle(Map.of("base.apk", TestFiles.base().file(ARM + "libmore.so", library("libEGL.so")).make()));
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        PrintStream before = System.out;
        System.setOut(new PrintStream(output, true));
        try {
            StageInstalledNative.main(new String[] {"--dynamic-module=libmore.so", TestFiles.READER.toString(), bundle.toString(), TestFiles.PACKAGE, TestFiles.signer("one"),
                    "libgame.so", stage.toString(), "base.apk"});
        } finally {
            System.setOut(before);
        }
        Check.equal("DDB runtime dependency: libEGL.so\nDDB runtime dependency: liblog.so\n", output.toString());
        Check.equal(List.of("libgame.so", "libmore.so"), names(stage));
    }
}
