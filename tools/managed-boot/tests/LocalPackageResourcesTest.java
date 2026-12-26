package ddb.runtime;

import android.content.ComponentName;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.content.res.Resources;
import java.nio.file.Files;
import java.nio.file.Paths;

public final class LocalPackageResourcesTest {
    private static final String PKG = "org.northloop.ddb.fixture";
    private static int checks;

    public static void main(String[] args) throws Exception {
        String manifest = Files.readString(Paths.get(args[0]));
        String report = Files.readString(Paths.get(args[1]));
        StartupProfile profile = StartupProfile.parse(manifest, report);
        LocalPackageManager pm = new LocalPackageManager(profile);
        PackageInfo plain = pm.getPackageInfo(PKG, 0);
        PackageInfo meta = pm.getPackageInfo(PKG, PackageManager.PackageInfoFlags.of(PackageManager.GET_META_DATA));
        require(plain.getLongVersionCode() == 0x200000001L && "1.0".equals(plain.versionName), "admitted version");
        require(plain.applicationInfo.metaData == null, "metadata opt-in");
        require("startup-app".equals(meta.applicationInfo.metaData.getString("fixture.application")), "requested metadata");
        meta.setLongVersionCode(0);
        meta.applicationInfo.metaData.putString("fixture.application", "overwritten");
        PackageInfo fresh = pm.getPackageInfo(PKG, PackageManager.GET_META_DATA);
        require(fresh.getLongVersionCode() == 0x200000001L
                && "startup-app".equals(fresh.applicationInfo.metaData.getString("fixture.application")), "defensive snapshots");
        require("DDB authored boot fixture".contentEquals(pm.getApplicationLabel(fresh.applicationInfo)), "default label");
        require(pm.getLaunchIntentForPackage("example.foreign") == null, "no foreign intent");
        expect(PackageManager.NameNotFoundException.class, () -> pm.getPackageInfo("example.foreign", 0));
        expect(PackageManager.NameNotFoundException.class,
                () -> pm.getActivityInfo(new ComponentName(PKG, PKG + ".UnknownActivity"), 0));
        expect(UnsupportedOperationException.class,
                () -> pm.getPackageInfo(PKG, PackageManager.PackageInfoFlags.of(1L << 40)));
        ProviderInfo provider = pm.resolveContentProvider(PKG + ".early", 0);
        require(provider != null && provider.initOrder == 100 && !provider.exported && provider.metaData == null, "authority scope");
        require(pm.resolveContentProvider("example.foreign", 0) == null, "no foreign provider");
        Resources res = pm.getResourcesForApplication(PKG);
        int str = res.getIdentifier(PKG + ":string/startup_app_alias", null, null);
        int bool = res.getIdentifier("startup_bool_alias", "bool", PKG);
        int integer = res.getIdentifier("integer/startup_number", null, PKG);
        int color = res.getIdentifier("unsupported_color", "color", PKG);
        require("ddb-authored-startup-v1".equals(res.getString(str)) && res.getBoolean(bool)
                && res.getInteger(integer) == -23, "scalar values");
        require(res.getResourcePackageName(str).equals(PKG) && res.getResourceTypeName(str).equals("string")
                && res.getResourceEntryName(str).equals("startup_app_alias"), "name/type metadata");
        require(res.getIdentifier("android:string/startup_app_alias", null, PKG) == 0, "no foreign resource");
        require(res.getResourceTypeName(color).equals("color"), "unsupported type retains declaration");
        expect(Resources.NotFoundException.class, () -> res.getString(color));
        expect(Resources.NotFoundException.class, () -> res.getInteger(str));
        expect(Resources.NotFoundException.class, () -> res.getResourceName(0x01010000));

        String cycle = report.replace("() @string/startup_marker", "() @string/startup_app_alias");
        Resources cyclic = StartupProfile.parse(manifest, cycle).packageResources;
        expect(Resources.NotFoundException.class, () -> cyclic.getString(str));
        String foreign = report.replace("() @string/startup_marker", "() @android:string/startup_marker");
        Resources foreignRef = StartupProfile.parse(manifest, foreign).packageResources;
        expect(Resources.NotFoundException.class, () -> foreignRef.getString(str));
        String unknownVersion = manifest.replaceFirst("(?m)(versionName(?:\\(0x[0-9a-fA-F]{8}\\))?=)[^\\n]+", "$1@0x7fffffff");
        String unknownLabel = unknownVersion.replaceFirst("(?m)(label(?:\\(0x[0-9a-fA-F]{8}\\))?=)[^\\n]+", "$1@0x7fffffff");
        LocalPackageManager optional = new LocalPackageManager(StartupProfile.parse(unknownLabel, report));
        PackageInfo omitted = optional.getPackageInfo(PKG, 0);
        require(omitted.getLongVersionCode() == 0x200000001L && omitted.versionName == null,
                "unsupported display-only version is absent; numeric identity unchanged");
        expect(Resources.NotFoundException.class, () -> optional.getApplicationLabel(omitted.applicationInfo));
        String escapedLabel = manifest.replaceFirst("(?m)(label(?:\\(0x[0-9a-fA-F]{8}\\))?=)[^\\n]+",
                "$1\"with \"quotes\"\"");
        LocalPackageManager escaped = new LocalPackageManager(StartupProfile.parse(escapedLabel, report));
        require(escaped.getApplicationInfo(PKG, 0).nonLocalizedLabel == null, "unavailable literal label not invented");
        expect(Resources.NotFoundException.class, () -> escaped.getApplicationLabel(escaped.getApplicationInfo(PKG, 0)));
        System.out.println("DDB local package/resources: " + checks + " assertions.");
    }

    private static void require(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
        checks++;
    }
    private static void expect(Class<? extends Exception> expected, Checked run) throws Exception {
        try { run.call(); }
        catch (Exception e) { require(expected.isInstance(e), "expected " + expected + ", got " + e); return; }
        throw new AssertionError("expected failure " + expected);
    }
    private interface Checked { void call() throws Exception; }
    private LocalPackageResourcesTest() { }
}
