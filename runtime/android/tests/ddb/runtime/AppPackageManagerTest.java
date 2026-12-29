package ddb.runtime;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.PackageManager.NameNotFoundException;
import android.content.pm.ProviderInfo;
import android.content.res.Resources;
import ddb.testing.Check;

import static ddb.runtime.Report.activity;
import static ddb.runtime.Report.app;
import static ddb.runtime.Report.appWith;
import static ddb.runtime.Report.metadata;
import static ddb.runtime.Report.provider;
import static ddb.runtime.Report.read;
import static ddb.runtime.Report.text;

final class AppPackageManagerTest {
    private static final int METADATA = PackageManager.GET_META_DATA;
    private static final ComponentName MAIN = new ComponentName("test.app", "test.app.Main");
    private static final ComponentName PROVIDER = new ComponentName("test.app", "test.app.P");

    private static AppPackageManager packages() {
        return new AppPackageManager(read(appWith(new Report("application").with(activity(".Main").with(metadata("screen", "1")), metadata("all", "2"),
                provider(".P", "one;two").android("initOrder", "3").with(metadata("part", "3")))).android("versionCode", "7").android("versionName", text("1.2"))));
    }

    static void tellsAboutTheApp() throws Exception {
        PackageInfo info = packages().getPackageInfo("test.app", METADATA);
        Check.equal("test.app", info.packageName);
        Check.equal("1.2", info.versionName);
        Check.equal(7L, info.getLongVersionCode());
        ApplicationInfo application = info.applicationInfo;
        Check.equal(2, application.metaData.getInt("all"));
        Check.equal("/fixture", application.nativeLibraryDir);
        Check.equal("test.app", application.processName);
        Check.equal(35, application.targetSdkVersion);
        Check.equal(1, application.minSdkVersion);
        Check.equal("android.app.Application", application.className);
        Check.equal(null, packages().getApplicationInfo("test.app", 0).metaData);
    }

    static void tellsAboutComponents() throws Exception {
        ActivityInfo activity = packages().getActivityInfo(MAIN, METADATA);
        Check.equal("test.app.Main", activity.name);
        Check.equal(1, activity.metaData.getInt("screen"));
        Check.that(activity.exported && activity.enabled, "others may start it");
        ProviderInfo provider = packages().getProviderInfo(PROVIDER, 0);
        Check.equal("one;two", provider.authority);
        Check.equal(3, provider.initOrder);
        Check.equal(null, provider.metaData);
        Check.equal("test.app.P", packages().resolveContentProvider("two", METADATA).name);
        Check.equal(null, packages().resolveContentProvider("one;two", 0));
    }

    static void answersAreCopies() throws Exception {
        AppPackageManager packages = packages();
        packages.getApplicationInfo("test.app", METADATA).metaData.putInt("all", 99);
        Check.equal(2, packages.getApplicationInfo("test.app", METADATA).metaData.getInt("all"));
        Check.equal(null, new AppPackageManager(read(app())).getApplicationInfo("test.app", METADATA).metaData);
    }

    static void takesTheNewerFlagsToo() throws Exception {
        AppPackageManager packages = packages();
        Check.equal(7L, packages.getPackageInfo("test.app", PackageManager.PackageInfoFlags.of(0)).getLongVersionCode());
        Check.equal(2, packages.getApplicationInfo("test.app", PackageManager.ApplicationInfoFlags.of(METADATA)).metaData.getInt("all"));
        PackageManager.ComponentInfoFlags none = PackageManager.ComponentInfoFlags.of(0);
        Check.equal("test.app.Main", packages.getActivityInfo(MAIN, none).name);
        Check.equal("test.app.P", packages.getProviderInfo(PROVIDER, none).name);
        Check.equal("test.app.P", packages.resolveContentProvider("one", none).name);
        Check.fails(UnsupportedOperationException.class, "package flags 100000080", () ->
                packages.getPackageInfo("test.app", PackageManager.PackageInfoFlags.of(1L << 32 | METADATA)));
        Check.fails(UnsupportedOperationException.class, "package flags 1", () -> packages.getPackageInfo("test.app", 1));
    }

    static void knowsNoOtherApp() {
        AppPackageManager packages = packages();
        Check.fails(NameNotFoundException.class, "other", () -> packages.getPackageInfo("other", 0));
        Check.fails(NameNotFoundException.class, "other", () -> packages.getApplicationInfo("other", 0));
        Check.fails(NameNotFoundException.class, "no component", () -> packages.getActivityInfo(null, 0));
        Check.fails(NameNotFoundException.class, "unknown Activity", () -> packages.getActivityInfo(PROVIDER, 0));
        Check.fails(NameNotFoundException.class, "unknown provider", () -> packages.getProviderInfo(MAIN, 0));
        Check.fails(NameNotFoundException.class, "other", () -> packages.getResourcesForApplication("other"));
        Check.equal(null, packages.getLaunchIntentForPackage("other"));
        Check.that(!packages.hasSystemFeature("android.hardware.touchscreen"), "no feature");
        Check.that(new NameNotFoundException().getMessage() == null, "a failure without a message");
    }

    static void startsItself() throws Exception {
        AppPackageManager packages = packages();
        Intent intent = packages.getLaunchIntentForPackage("test.app");
        Check.equal(MAIN, intent.getComponent());
        Check.that(intent.hasCategory(Intent.CATEGORY_LAUNCHER) && intent.getFlags() == Intent.FLAG_ACTIVITY_NEW_TASK, "as a home screen would");
        Check.that(packages.getResourcesForApplication(packages.getApplicationInfo("test.app", 0)) == packages.getResourcesForApplication("test.app"), "its resources");
    }

    private static CharSequence label(String raw) throws Exception {
        Report application = new Report("application").with(activity(".Main"));
        if (raw != null) application.android("label", raw);
        AppPackageManager packages = new AppPackageManager(read(appWith(application), "    resource 0x7f010001 string/name", "      () \"Name\""));
        return packages.getApplicationLabel(packages.getApplicationInfo("test.app", 0));
    }
    static void hasALabel() throws Exception {
        Check.equal("Text", label(text("Text")));
        Check.equal("Name", label("@0x7f010001"));
        Check.equal("test.app", label(null));
        Check.fails(Resources.NotFoundException.class, "unreadable", () -> label("5"));
        Check.fails(Resources.NotFoundException.class, "no resource", () -> label("@0x7f010002"));
        Check.fails(IllegalArgumentException.class, "not this app", () -> packages().getApplicationLabel(null));
        Check.fails(IllegalArgumentException.class, "not this app", () -> packages().getApplicationLabel(new ApplicationInfo()));
    }

    static void theContextPassesItOn() {
        AppContext context = TestApp.context(read(app()));
        Check.equal("test.app", context.getPackageName());
        Check.equal("test.app", context.getApplicationInfo().packageName);
        Check.equal(TestApp.class.getClassLoader(), context.getClassLoader());
        Check.equal(context.packages, context.getPackageManager());
        Check.that(context.getResources() != null && context.getAssets() != null, "it has resources and assets");
        Check.fails(IllegalStateException.class, "no Application yet", context::getApplicationContext);
        for (String service : new String[] {Context.AUDIO_SERVICE, Context.CLIPBOARD_SERVICE, Context.TELEPHONY_SERVICE})
            Check.that(context.getSystemService(service) == context.getSystemService(service), service);
        Check.equal(null, context.getSystemService("none"));
        // Only the build makes the class of this one.
        Check.equal(null, context.getSystemService("vibrator"));
        Check.that(context.getTheme() == context.getTheme() && context.getContentResolver() == context.getContentResolver(), "always the same");
    }
}
