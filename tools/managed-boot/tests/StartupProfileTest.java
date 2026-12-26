package ddb.runtime;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;

public final class StartupProfileTest {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android:";
    private static final String EXPORTED = "A: " + ANDROID + "exported(0x01010010)=false";
    private static final String PKG = "org.northloop.ddb.fixture";
    private static int cases;

    public static void main(String[] args) throws Exception {
        String xml = Files.readString(Paths.get(args[0]), StandardCharsets.UTF_8);
        String res = Files.readString(Paths.get(args[1]), StandardCharsets.UTF_8);
        StartupProfile p = StartupProfile.parse(xml, res);
        check(p.packageName.equals(PKG) && p.activityName.equals(PKG + ".BootActivity"), "launch target");
        check(p.minSdk == 28 && p.targetSdk == 35, "probe target API");
        check(p.factoryName.endsWith("$Factory") && p.applicationName.endsWith("$FixtureApplication"), "application/factory names");
        check(p.providers.size() == 2 && p.providers.get(0).name.endsWith("$EarlyProvider")
                && p.providers.get(1).name.endsWith("$LateProvider"), "only enabled providers in descending init order");
        StartupProfile.Provider early = p.providers.get(0);
        check(early.initOrder == 100 && early.authority.equals(PKG + ".early"), "provider metadata identity");
        check(early.metadata.getInt("fixture.number") == 29 && early.metadata.getBoolean("fixture.startup_ok"), "typed values");
        int id = early.metadata.getInt("fixture.resource_id");
        check("ddb-authored-startup-v1".equals(p.strings.get(id))
                && p.strings.get(id).equals(early.metadata.getString("fixture.marker")), "manifest @id and resource string");
        check("startup-app".equals(p.applicationMetadata.getString("fixture.application")), "application string");

        expect(xml.replace(EXPORTED, EXPORTED.replace("false", "true")), res, "exported, remote");
        expect(replaceOnce(xml, EXPORTED, EXPORTED + "\n            A: " + ANDROID + "process=\":worker\""), res,
                "nonlocal component process");
        expect(replaceOnce(xml, EXPORTED, EXPORTED + "\n            A: " + ANDROID + "grantUriPermissions=true"), res,
                "exported, remote");
        expect(replaceOnce(xml, EXPORTED, EXPORTED + "\n            A: " + ANDROID + "readPermission=\"example.permission.READ\""), res,
                "exported, remote");
        expect(xml.replace(PKG + ".late", PKG + ".early"), res, "duplicate provider authority");
        expect(replaceOnce(xml, EXPORTED, EXPORTED + "\n            " + EXPORTED), res, "ambiguous or excessive");
        expect(replaceOnce(xml, "A: package=", "A: split=\"optional\"\n    A: package="), res, "standalone base manifest");
        expect(xml.replace("android.intent.action.MAIN", "android.intent.action.VIEW"), res, "missing enabled");
        expect(xml.replace("            A: " + ANDROID + "exported(0x01010010)=true\n", ""), res,
                "launcher requires explicit exported attribute");
        expect(replaceOnce(xml, "A: package=", "A: " + ANDROID + "requiredSplitTypes=\"base__abi\"\n    A: package="), res,
                "standalone base cannot require external splits");
        expect(replaceOnce(xml, "      E: uses-sdk", "      E: uses-split (line=1)\n      E: uses-sdk"), res,
                "standalone base cannot require external splits");
        String needsSplit = xml.replaceFirst("E: application \\(line=[0-9]+\\)\n",
                "$0        A: " + ANDROID + "isSplitRequired=true\n");
        expect(needsSplit, res, "standalone base cannot require external splits");
        expect(replaceOnce(xml, "E: activity (", "E: activity-alias ("), res, "launcher aliases");
        expect(xml + "x".repeat(196609), res, "report exceeds budget");
        expect(xml, res.replace("() true", "() \"true\""), "metadata references unsupported resource");

        String noProviders = xml.replaceAll("(?m)^ {10}E: provider [^\\n]*\\n(?: {12,}[^\\n]*\\n)*", "");
        StartupProfile none = StartupProfile.parse(noProviders, res);
        check(none.providers.isEmpty(), "provider-free launcher control");
        String protectedApp = noProviders.replaceFirst("E: application \\(line=[0-9]+\\)\n",
                "$0        A: " + ANDROID + "permission=\"example.permission.PROTECTED\"\n");
        expect(protectedApp, res, "launcher lacks local front-door access");

        String disabledLate = replaceOnce(xml, EXPORTED, EXPORTED + "\n            A: " + ANDROID + "enabled=false");
        StartupProfile one = StartupProfile.parse(disabledLate, res);
        check(one.providers.size() == 1 && one.providers.get(0).name.endsWith("$EarlyProvider"), "manifest disabled provider");
        System.out.println("Managed startup profile: " + cases + " assertions, including required provider fail-closed modes.");
    }

    private static String replaceOnce(String src, String old, String value) {
        int begin = src.indexOf(old);
        if (begin < 0) throw new AssertionError("fixture shape changed");
        return src.substring(0, begin) + value + src.substring(begin + old.length());
    }

    private static void expect(String xml, String res, String message) {
        try {
            StartupProfile.parse(xml, res);
            throw new AssertionError("unsupported manifest accepted: " + message);
        } catch (IllegalArgumentException rejected) {
            check(rejected.getMessage().contains(message), "expected " + message + " but got " + rejected.getMessage());
        }
    }

    private static void check(boolean pass, String description) {
        if (!pass) throw new AssertionError(description);
        cases++;
    }

    private StartupProfileTest() { }
}
