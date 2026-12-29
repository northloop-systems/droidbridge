import ddb.testing.Check;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;

final class InstallIdentityTest {
    private static final Set<String> ARM = Set.of("arm64-v8a");
    private static final Set<String> NONE = Set.of();
    private static final int VERSION = 0x0101021b, MAJOR = 0x01010576, FEATURE = 0x0101055b, NEEDS_SPLITS = 0x01010591, NEEDED = 0x0101064e, TYPES = 0x0101064f, NAME = 0x01010003, CODE = 0x0101000c;

    private static BinaryXmlWriter.Tag manifest(String split) {
        BinaryXmlWriter.Tag tag = new BinaryXmlWriter.Tag("manifest").plain("package", "test.app").number("versionCode", VERSION, 7);
        return split.isEmpty() ? tag : tag.plain("split", split);
    }
    private static InstallIdentity parse(BinaryXmlWriter.Tag manifest, Set<String> abis) throws IOException { return InstallIdentity.parse(BinaryXmlWriter.write(manifest), abis); }

    static void readsWhatItSays() throws Exception {
        InstallIdentity found = parse(manifest("feature.b").number("versionCodeMajor", MAJOR, 3).flag("isFeatureSplit", FEATURE, true).flag("isSplitRequired", NEEDS_SPLITS, true)
                .text("requiredSplitTypes", NEEDED, "a,b").text("splitTypes", TYPES, "c").with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME, "feature.a")), ARM);
        Check.equal(new InstallIdentity("test.app", 7, 3, "feature.b", "", "feature.a", true, true, Set.of("a", "b"), Set.of("c"), ARM, false), found);
        Check.equal("feature.a", parse(manifest("config").plain("configForSplit", "feature.a"), NONE).configOf());
        Check.equal(new InstallIdentity("test.app", 7, 0, "", "", "", false, false, NONE, NONE, NONE, false), parse(manifest("").text("splitTypes", TYPES, ""), NONE));
    }

    static void refusesOddManifests() {
        List<BinaryXmlWriter.Tag> wrong = List.of(new BinaryXmlWriter.Tag("other").plain("package", "test.app"), new BinaryXmlWriter.Tag("manifest"),
                new BinaryXmlWriter.Tag("manifest").plain("package", "single"), new BinaryXmlWriter.Tag("manifest").plain("package", "a." + "x".repeat(255)),
                manifest("").with(new BinaryXmlWriter.Tag("overlay")), manifest("a b"), manifest("x".repeat(129)), manifest("").text("splitTypes", TYPES, "a,"),
                manifest("").text("splitTypes", TYPES, "a,a"), manifest("a").with(new BinaryXmlWriter.Tag("uses-split")),
                manifest("a").with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME, "b"), new BinaryXmlWriter.Tag("uses-split").text("name", NAME, "c")),
                // The same names with another namespace, number or type.
                manifest("").put(BinaryXmlWriter.ANDROID, "split", 0, 3, "a"), manifest("").plain("isFeatureSplit", "a"),
                manifest("").flag("isFeatureSplit", FEATURE + 1, true), manifest("").put(BinaryXmlWriter.ANDROID, "isSplitRequired", NEEDS_SPLITS, 0x10, 1),
                manifest("").with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME + 1, "b")));
        for (BinaryXmlWriter.Tag tag : wrong) Check.fails(IOException.class, "manifest", () -> parse(tag, NONE));
        Check.fails(IOException.class, "manifest", () -> parse(manifest(""), Set.of("mips")));
    }

    private static BinaryXmlWriter.Tag application() { return new BinaryXmlWriter.Tag("application").flag("hasCode", CODE, false); }
    private static BinaryXmlWriter.Tag bundle(String name) { return new BinaryXmlWriter.Tag(BinaryXmlWriter.BUNDLE, name); }
    private static BinaryXmlWriter.Tag module() {
        return bundle("module").put(BinaryXmlWriter.BUNDLE, "type", 0, 3, "asset-pack").with(bundle("fusing"), bundle("delivery").with(bundle("install-time")));
    }
    private static boolean isPack(BinaryXmlWriter.Tag... children) throws IOException {
        return parse(manifest("pack").flag("isFeatureSplit", FEATURE, true).with(children), NONE).assetPack();
    }

    static void knowsAssetPacks() throws Exception {
        Check.that(isPack(application(), module()) && isPack(module(), application()), "in both orders");
        InstallIdentity pack = parse(manifest("pack").flag("isFeatureSplit", FEATURE, true).with(application(), module()), NONE);
        Check.that(pack.isForAssets(), "it is only for assets");
        Check.that(!isPack() && !isPack(application()) && !isPack(application(), application()) && !isPack(module(), module()), "both must be there");
        Check.that(!isPack(application(), module(), new BinaryXmlWriter.Tag("other")), "and nothing else");
        Check.that(!isPack(application().with(new BinaryXmlWriter.Tag("activity")), module()), "no components");
        Check.that(!isPack(new BinaryXmlWriter.Tag("application").flag("hasCode", CODE, true), module()) && !isPack(new BinaryXmlWriter.Tag("application"), module())
                && !isPack(application().plain("other", "a"), module()) && !isPack(new BinaryXmlWriter.Tag("application").text("hasCode", CODE, "no"), module()), "it has no code");
        Check.that(!isPack(application(), bundle("module").with(bundle("delivery").with(bundle("install-time")))), "it says what it is");
        Check.that(!isPack(application(), bundle("module").put(BinaryXmlWriter.BUNDLE, "type", 0, 3, "feature").with(bundle("delivery").with(bundle("install-time")))), "another kind");
        BinaryXmlWriter.Tag type = bundle("module").put(BinaryXmlWriter.BUNDLE, "type", 0, 3, "asset-pack");
        Check.that(!isPack(application(), type), "it is delivered");
        Check.that(!isPack(application(), type.with(bundle("delivery"))), "somehow");
        Check.that(!isPack(application(), module().with(bundle("delivery").with(bundle("install-time")))), "in one way");
        Check.that(!isPack(application(), module().with(bundle("other"))), "and in no other");
        Check.that(!isPack(application(), bundle("module").put(BinaryXmlWriter.BUNDLE, "type", 0, 3, "asset-pack").with(bundle("delivery").with(bundle("on-demand")))), "not later");
        Check.that(!isPack(application(), bundle("module").put(BinaryXmlWriter.BUNDLE, "type", 0, 3, "asset-pack")
                .with(bundle("delivery").with(bundle("install-time").with(bundle("conditions"))))), "not only sometimes");
    }

    static void knowsWhatIsForAssets() throws Exception {
        Check.that(parse(manifest("config"), NONE).isForAssets(), "a split with nothing else");
        Check.that(!parse(manifest(""), NONE).isForAssets(), "not the base");
        Check.that(!parse(manifest("config"), ARM).isForAssets(), "not with libraries");
        Check.that(!parse(manifest("a").flag("isFeatureSplit", FEATURE, true), NONE).isForAssets(), "not a feature");
        Check.that(!parse(manifest("a").plain("configForSplit", "b"), NONE).isForAssets(), "not a part of one");
        Check.that(!parse(manifest("a").with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME, "b")), NONE).isForAssets(), "nor one that needs others");
    }

    private static InstallIdentity apk(String split, Set<String> abis, Consumer<BinaryXmlWriter.Tag> more) {
        BinaryXmlWriter.Tag tag = manifest(split);
        more.accept(tag);
        try {
            return parse(tag, abis);
        } catch (IOException failure) {
            throw new AssertionError(failure);
        }
    }
    private static InstallIdentity apk(String split, Set<String> abis) { return apk(split, abis, tag -> { }); }
    private static InstallIdentity feature(String split, String... uses) {
        return apk(split, NONE, tag -> {
            tag.flag("isFeatureSplit", FEATURE, true);
            for (String one : uses) tag.with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME, one));
        });
    }
    private static final InstallIdentity BASE = apk("", ARM);
    private static final InstallIdentity WITHOUT = apk("", NONE);

    private static void refuses(String why, InstallIdentity... apks) { Check.fails(IOException.class, why, () -> InstallIdentity.verify(List.of(apks), "test.app")); }

    static void acceptsWhatBelongsTogether() throws Exception {
        InstallIdentity needy = apk("", NONE, tag -> tag.flag("isSplitRequired", NEEDS_SPLITS, true).text("requiredSplitTypes", NEEDED, "base__abi"));
        InstallIdentity arm = apk("config.arm64_v8a", ARM, tag -> tag.text("splitTypes", TYPES, "base__abi")), bare = apk("config.arm64_v8a", ARM, tag -> tag.text("splitTypes", TYPES, "abi"));
        InstallIdentity ofFeature = apk("a.config", ARM, tag -> tag.plain("configForSplit", "a").text("splitTypes", TYPES, "a__abi"));
        for (List<InstallIdentity> good : List.of(List.of(BASE), List.of(apk("", Set.of("arm64-v8a", "x86"))), List.of(needy, arm), List.of(WITHOUT, bare), List.of(BASE, apk("config.en", NONE)),
                List.of(BASE, feature("a"), feature("b", "a"), feature("c", "b"), ofFeature)))
            InstallIdentity.verify(good, "test.app");
    }

    static void refusesWhatDoesNot() {
        Check.fails(IOException.class, "invalid package name", () -> InstallIdentity.verify(List.of(BASE), "app"));
        refuses("none or too many");
        InstallIdentity[] many = new InstallIdentity[9];
        java.util.Arrays.setAll(many, i -> apk(i == 0 ? "" : "c" + i, ARM));
        refuses("none or too many", many);
        Check.fails(IOException.class, "another package", () -> InstallIdentity.verify(List.of(BASE), "other.app"));
        refuses("the same one twice", BASE, BASE);
        refuses("no base", apk("a", ARM));
        refuses("no base", apk("", ARM, tag -> tag.flag("isFeatureSplit", FEATURE, true)));
        refuses("the base needs others", apk("", ARM, tag -> tag.flag("isSplitRequired", NEEDS_SPLITS, true)));
        refuses("not for arm64-v8a", WITHOUT);
        refuses("not for arm64-v8a", apk("", Set.of("x86")));
        refuses("another version", BASE, apk("a", NONE, tag -> tag.number("versionCodeMajor", MAJOR, 1)));
        refuses("a split that needs others", BASE, apk("a", NONE, tag -> tag.flag("isSplitRequired", NEEDS_SPLITS, true)));
        refuses("one is missing", apk("", ARM, tag -> tag.text("requiredSplitTypes", NEEDED, "base__density")));
        refuses("a split of two kinds", BASE, feature("a"), apk("b", NONE, tag -> tag.flag("isFeatureSplit", FEATURE, true).plain("configForSplit", "a")));
        refuses("a split of two kinds", BASE, feature("a"), apk("b", NONE, tag -> tag.with(new BinaryXmlWriter.Tag("uses-split").text("name", NAME, "a"))));
        refuses("a feature is missing", BASE, apk("b", NONE, tag -> tag.plain("configForSplit", "a")));
        refuses("a feature is missing", BASE, feature("b", "a"));
        refuses("a feature is missing", BASE, apk("a", NONE), feature("b", "a"));
        refuses("features that need each other", BASE, feature("a", "b"), feature("b", "a"));
        refuses("features that need each other", BASE, feature("a", "a"));
        InstallIdentity arm = apk("one", ARM, tag -> tag.text("splitTypes", TYPES, "base__abi"));
        for (InstallIdentity wrong : List.of(apk("two", ARM, tag -> tag.text("splitTypes", TYPES, "base__abi")), apk("two", NONE, tag -> tag.text("splitTypes", TYPES, "abi")),
                apk("two", ARM, tag -> tag.text("splitTypes", TYPES, "a__abi")))) {
            List<InstallIdentity> all = new ArrayList<>(List.of(WITHOUT, arm, wrong));
            refuses("wrong architecture", all.toArray(InstallIdentity[]::new));
        }
        refuses("wrong architecture", apk("", ARM, tag -> tag.text("splitTypes", TYPES, "base__abi")));
    }
}
