import java.io.IOException;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/** What an APK's manifest says about how it belongs to the others of its app. */
record InstallIdentity(String packageName, int version, int versionMajor, String split, String configOf, String uses,
                       boolean feature, boolean splitRequired, Set<String> requiredTypes, Set<String> types,
                       Set<String> abis, boolean assetPack) {
    static final String ABI = "arm64-v8a";
    static final int MAX_APKS = 8;
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";
    private static final String BUNDLE = "http://schemas.android.com/apk/distribution";
    private static final Pattern PACKAGE = Pattern.compile("[A-Za-z][A-Za-z0-9_]*(?:\\.[A-Za-z][A-Za-z0-9_]*)+");
    private static final Pattern SPLIT = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}");
    private static final int MAX_PACKAGE = 255;
    private static final Set<String> ABIS = Set.of(ABI, "armeabi-v7a", "riscv64", "x86", "x86_64");
    /** Android goes by these numbers of its attributes, and not by their names. */
    private static final Map<String, Integer> NUMBERS = Map.of("name", 0x01010003, "hasCode", 0x0101000c,
            "versionCode", 0x0101021b, "versionCodeMajor", 0x01010576, "isFeatureSplit", 0x0101055b,
            "isSplitRequired", 0x01010591, "requiredSplitTypes", 0x0101064e, "splitTypes", 0x0101064f);

    private static final Set<String> PLAIN = Set.of("package", "split", "configForSplit");

    /** If there can only be assets in it, and it is installed together with the app. */
    boolean isForAssets() {
        return !split.isEmpty() && (!feature || assetPack) && configOf.isEmpty() && uses.isEmpty() && abis.isEmpty();
    }

    private static void require(boolean valid, String why) throws IOException {
        if (!valid) throw new IOException("the APKs do not belong together: " + why);
    }

    /** Throws unless these are all of one app, and that has what it needs. */
    static void verify(List<InstallIdentity> all, String packageName) throws IOException {
        require(PACKAGE.matcher(packageName).matches(), "invalid package name");
        require(!all.isEmpty() && all.size() <= MAX_APKS, "none or too many");
        Map<String, InstallIdentity> bySplit = new HashMap<>();
        Set<String> abis = new HashSet<>();
        for (InstallIdentity apk : all) {
            require(apk.packageName.equals(packageName), "another package");
            require(bySplit.putIfAbsent(apk.split, apk) == null, "the same one twice");
            abis.addAll(apk.abis);
        }
        InstallIdentity base = bySplit.get("");
        require(base != null && !base.feature && base.configOf.isEmpty() && base.uses.isEmpty(), "no base");
        require(!base.splitRequired || all.size() > 1, "the base needs others");
        require(abis.equals(Set.of(ABI)), "not for " + ABI);
        Set<String> types = new HashSet<>();
        for (InstallIdentity apk : all) apk.verifyBeside(base, bySplit, types);
        for (InstallIdentity apk : all) require(types.containsAll(apk.requiredTypes), "one is missing");
    }

    private void verifyBeside(InstallIdentity base, Map<String, InstallIdentity> all, Set<String> types) throws IOException {
        require(version == base.version && versionMajor == base.versionMajor, "another version");
        require(split.isEmpty() || !splitRequired, "a split that needs others");
        for (String type : this.types) {
            if (!type.equals("abi") && !type.endsWith("__abi")) continue;
            // The base's is called base__abi or just abi.
            String owner = type.equals("abi") ? "" : type.substring(0, type.length() - "__abi".length());
            if (owner.equals("base")) owner = "";
            require(abis.contains(ABI) && !feature && !split.isEmpty() && owner.equals(configOf) && !types.contains(type),
                    "wrong architecture");
        }
        types.addAll(this.types);
        require(feature ? configOf.isEmpty() : uses.isEmpty(), "a split of two kinds");
        if (!configOf.isEmpty()) feature(all, configOf);
        Set<String> seen = new HashSet<>(Set.of(split));
        for (String next = uses; !next.isEmpty(); next = feature(all, next).uses) require(seen.add(next), "features that need each other");
    }

    private static InstallIdentity feature(Map<String, InstallIdentity> all, String split) throws IOException {
        InstallIdentity found = all.get(split);
        require(found != null && found.feature, "a feature is missing");
        return found;
    }

    /** The architectures are those that the APK has libraries for. */
    static InstallIdentity parse(byte[] manifest, Set<String> abis) throws IOException {
        BinaryXml.require(ABIS.containsAll(abis));
        BinaryXml.Element root = BinaryXml.parse(manifest);
        BinaryXml.require(root.name().equals(plain("manifest")));
        String uses = "";
        for (BinaryXml.Element child : root.children()) {
            BinaryXml.require(!child.name().local().equals("overlay"));
            if (!child.name().equals(plain("uses-split"))) continue;
            BinaryXml.require(uses.isEmpty());
            uses = name(android(child, "name"));
            BinaryXml.require(!uses.isEmpty());
        }
        for (BinaryXml.Attribute attribute : root.attributes()) checkNamespace(attribute);
        BinaryXml.Attribute own = root.attribute(plain("package"));
        BinaryXml.require(own != null && own.text().length() <= MAX_PACKAGE && PACKAGE.matcher(own.text()).matches());
        return new InstallIdentity(own.text(), number(root, "versionCode"), number(root, "versionCodeMajor"),
                name(root.attribute(plain("split"))), name(root.attribute(plain("configForSplit"))), uses,
                flag(root, "isFeatureSplit"), flag(root, "isSplitRequired"), names(root, "requiredSplitTypes"), names(root, "splitTypes"),
                Set.copyOf(abis), isAssetPack(root));
    }

    /** These mean nothing to Android with another namespace or number, so an APK that has that hides something. */
    private static void checkNamespace(BinaryXml.Attribute attribute) throws IOException {
        String name = attribute.name.local();
        if (PLAIN.contains(name)) BinaryXml.require(attribute.name.namespace().isEmpty() && attribute.resource == 0);
        else if (NUMBERS.containsKey(name) && !name.equals("name") && !name.equals("hasCode"))
            BinaryXml.require(attribute.name.namespace().equals(ANDROID) && attribute.resource == NUMBERS.get(name));
    }

    private static BinaryXml.Name plain(String name) { return new BinaryXml.Name("", name); }
    private static BinaryXml.Attribute android(BinaryXml.Element element, String name) throws IOException {
        BinaryXml.Attribute attribute = element.attribute(new BinaryXml.Name(ANDROID, name));
        BinaryXml.require(attribute == null || attribute.resource == NUMBERS.get(name));
        return attribute;
    }
    private static int number(BinaryXml.Element root, String name) throws IOException {
        BinaryXml.Attribute attribute = android(root, name);
        return attribute == null ? 0 : attribute.number();
    }
    private static boolean flag(BinaryXml.Element root, String name) throws IOException {
        BinaryXml.Attribute attribute = android(root, name);
        return attribute != null && attribute.flag();
    }
    private static String name(BinaryXml.Attribute attribute) throws IOException {
        if (attribute == null || attribute.text().isEmpty()) return "";
        BinaryXml.require(SPLIT.matcher(attribute.text()).matches());
        return attribute.text();
    }
    private static Set<String> names(BinaryXml.Element root, String name) throws IOException {
        BinaryXml.Attribute attribute = android(root, name);
        if (attribute == null || attribute.text().isEmpty()) return Set.of();
        Set<String> all = new HashSet<>();
        for (String type : attribute.text().split(",", -1)) BinaryXml.require(SPLIT.matcher(type).matches() && all.add(type));
        return Set.copyOf(all);
    }

    /** If the manifest is just that of an asset pack that comes with the app, and says nothing else. */
    private static boolean isAssetPack(BinaryXml.Element root) throws IOException {
        if (root.children().size() != 2) return false;
        BinaryXml.Element first = root.children().get(0), second = root.children().get(1);
        boolean ordered = second.name().equals(plain("application"));
        BinaryXml.Element application = ordered ? second : first, module = ordered ? first : second;
        BinaryXml.Attribute code = android(application, "hasCode"), type = module.attribute(bundle("type"));
        if (!application.name().equals(plain("application")) || !application.children().isEmpty()
                || application.attributes().size() != 1 || code == null || code.type != BinaryXml.TYPE_BOOLEAN || code.flag()) return false;
        if (!module.name().equals(bundle("module")) || type == null || type.type != BinaryXml.TYPE_STRING
                || !type.text().equals("asset-pack")) return false;
        int deliveries = 0;
        for (BinaryXml.Element child : module.children()) {
            if (child.name().equals(bundle("fusing")) && child.children().isEmpty()) continue;
            if (!child.name().equals(bundle("delivery")) || child.children().isEmpty()) return false;
            for (BinaryXml.Element way : child.children())
                if (!way.name().equals(bundle("install-time")) || !way.children().isEmpty()) return false;
            deliveries++;
        }
        return deliveries == 1;
    }
    private static BinaryXml.Name bundle(String name) { return new BinaryXml.Name(BUNDLE, name); }
}
