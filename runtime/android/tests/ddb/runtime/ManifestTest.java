package ddb.runtime;

import android.os.Bundle;
import ddb.testing.Check;
import java.nio.charset.CharacterCodingException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;

import static ddb.runtime.Report.activity;
import static ddb.runtime.Report.app;
import static ddb.runtime.Report.appWith;
import static ddb.runtime.Report.launcher;
import static ddb.runtime.Report.metadata;
import static ddb.runtime.Report.named;
import static ddb.runtime.Report.provider;
import static ddb.runtime.Report.read;
import static ddb.runtime.Report.text;

final class ManifestTest {
    private static void refuses(String why, Report report) { Check.fails(IllegalArgumentException.class, why, () -> read(report)); }
    private static Report application() { return new Report("application").with(activity(".Main")); }

    static void theSmallestOne() {
        Manifest found = read(app());
        Check.equal("test.app", found.packageName);
        Check.equal(0L, found.versionCode);
        Check.equal(null, found.versionName);
        Check.equal(1, found.minSdk);
        Check.equal(35, found.targetSdk);
        Check.equal("android.app.Application", found.applicationName);
        Check.equal("android.app.AppComponentFactory", found.factoryName);
        Check.equal("test.app.Main", found.activityName);
        Check.that(found.labelText == null && found.labelResource == 0 && !found.labelUnreadable, "no label");
        Check.that(found.providers.isEmpty() && found.applicationMetadata.size() == 0, "nothing more");
    }

    static void aFullOne() {
        Report root = appWith(application().android("name", text("App")).android("appComponentFactory", text("other.Factory"))
                .android("label", "@0x7f010001").android("process", text("test.app"))
                .with(provider(".Late", "late").android("initOrder", "-1"), provider("a.First", "a;b").android("initOrder", "5"), provider(".Same", "same").android("initOrder", "5"),
                        provider(".Off", "off").android("enabled", "false")))
                .android("versionCode", "0xffffffff").android("versionCodeMajor", "2").android("versionName", "@0x7f010001");
        Manifest found = read(root, "    resource 0x7f010001 string/name", "      () \"Name\"");
        Check.equal((2L << 32) + 0xffffffffL, found.versionCode);
        Check.equal("Name", found.versionName);
        Check.equal("test.app.App", found.applicationName);
        Check.equal("other.Factory", found.factoryName);
        Check.equal(0x7f010001, found.labelResource);
        // The highest number starts first, and otherwise the first in the manifest.
        Check.equal(List.of("a.First", "test.app.Same", "test.app.Late"), found.providers.stream().map(one -> one.name).toList());
        Check.equal("a;b", found.providers.get(0).authority);
    }

    static void labels() {
        Check.equal("My app", read(appWith(application().android("label", text("My app")))).labelText);
        Check.that(read(appWith(application().android("label", "@string/x"))).labelUnreadable, "a label that cannot be read");
        Check.that(read(appWith(application().android("label", "5"))).labelUnreadable, "a label that is no text");
        Check.equal(null, read(app().android("versionName", "@0x7f010009")).versionName);
        Check.equal(null, read(app().android("versionName", "5")).versionName);
        Check.equal("1.0", read(app().android("versionName", text("1.0"))).versionName);
    }

    static void metadataOfEachType() {
        Bundle found = read(app(metadata("text", text("a")), metadata("number", "5"), metadata("hex", "0x10"), metadata("flag", "true"), metadata("part", "1.5"),
                metadata("from", "@0x7f010001"), named("meta-data", "id").android("resource", "@0x7f010001"),
                metadata("unity.splash-enable", "true"), metadata("androidx.work.WorkManagerInitializer", text("androidx.startup")), metadata("mine", text("androidx.startup"))),
                "    resource 0x7f010001 integer/n", "      () 7").applicationMetadata;
        Check.equal("a", found.getString("text"));
        Check.equal(5, found.getInt("number"));
        Check.equal(16, found.getInt("hex"));
        Check.equal(true, found.getBoolean("flag"));
        Check.equal(1.5f, found.getFloat("part"));
        Check.equal(7, found.getInt("from"));
        Check.equal(0x7f010001, found.getInt("id"));
        // Unity's logo needs more of Android than there is.
        Check.equal(false, found.getBoolean("unity.splash-enable", true));
        Check.equal(Set.of("text", "number", "hex", "flag", "part", "from", "id", "unity.splash-enable", "mine"), found.keySet());
    }

    static void theLastMetadataWithANameCounts() {
        Bundle found = read(app(metadata("a", "1"), metadata("b", "2"), metadata("a", "3"))).applicationMetadata;
        Check.equal(3, found.getInt("a"));
        Check.equal(2, found.size());
    }

    static void refusesOddMetadata() {
        refuses("metadata", app(metadata("", "1")));
        refuses("metadata", app(named("meta-data", "a")));
        refuses("metadata", app(metadata("a", "1").android("resource", "@0x7f010001")));
        refuses("metadata", app(metadata("a", "1").with(new Report("b"))));
        refuses("unknown value", app(metadata("a", "@0x7f010001")));
        refuses("expected a string", app(new Report("meta-data").android("value", "1")));
        Report[] many = new Report[129];
        for (int i = 0; i < many.length; i++) many[i] = metadata("n" + i, "1");
        refuses("too much metadata", app(many));
    }

    static void theLauncherMayPickTheActivity() {
        System.setProperty("ddb.activity", "other.Activity");
        Check.equal("other.Activity", read(app()).activityName);
    }

    static void findsTheActivityToStart() {
        Manifest found = read(appWith(new Report("application").with(named("activity", ".Hidden"), named("activity", ".Off").android("enabled", "false").with(launcher()),
                named("activity", ".Main").android("exported", "@0x7f010001").with(new Report("intent-filter").with(named("action", "other"), new Report("category")), launcher()))),
                "    resource 0x7f010001 bool/yes", "      () true");
        Check.equal("test.app.Main", found.activityName);
        // Before Android 12 an Activity did not have to say it.
        Report old = new Report("manifest").plain("package", text("test.app")).with(new Report("uses-sdk").android("targetSdkVersion", "30"),
                new Report("application").with(named("activity", ".Main").with(launcher())));
        Check.equal("test.app.Main", read(old).activityName);

        refuses("no Activity", appWith(new Report("application")));
        refuses("more than one Activity", app(activity(".Other")));
        refuses("another name", appWith(new Report("application").with(named("activity-alias", ".Main").with(launcher()))));
        refuses("does not say if it is exported", appWith(new Report("application").with(named("activity", ".Main").with(launcher()))));
        refuses("from outside", appWith(new Report("application").with(named("activity", ".Main").android("exported", "false").with(launcher()))));
        refuses("from outside", appWith(new Report("application").with(activity(".Main").android("permission", text("p")))));
        refuses("from outside", appWith(application().android("permission", text("p"))));
        refuses("requires data", appWith(new Report("application").with(named("activity", ".Main").android("exported", "true").with(launcher().with(new Report("data"))))));
        refuses("without a name", appWith(new Report("application").with(new Report("activity").android("exported", "true").with(launcher()))));
        refuses("invalid class name", appWith(new Report("application").with(activity("a-b.Main"))));
        refuses("invalid class name", appWith(new Report("application").with(activity("." + "x".repeat(240)))));
        refuses("expected true or false", appWith(new Report("application").with(named("activity", ".Main").android("exported", "1").with(launcher()))));
    }

    static void refusesAppsThatNeedMore() {
        refuses("not the manifest", new Report("other"));
        refuses("not the manifest", app().plain("split", text("config")));
        refuses("shares its user", app().android("sharedUserId", text("a.b")));
        for (String name : new String[] {"single", "1.a", "a..b", "a." + "x".repeat(192)})
            refuses("invalid package name", new Report("manifest").plain("package", text(name)));
        refuses("negative version", app().android("versionCodeMajor", "-1"));
        refuses("requires others", app().with(new Report("uses-split")));
        refuses("requires others", app().android("splitTypes", text("base__abi")));
        refuses("requires others", app().android("isolatedSplits", "true"));
        refuses("requires others", appWith(application().android("isSplitRequired", "true")));
        refuses("disabled", appWith(application().android("enabled", "false")));
        refuses("more than one process", appWith(application().android("process", text(":other"))));
        refuses("class loader", appWith(application().android("classLoader", text("a.B"))));
        refuses("class loader", appWith(application().android("zygotePreloadName", text("a.B"))));
        for (String[] sdk : new String[][] {{"0", "35"}, {"30", "29"}, {"1", "1001"}})
            refuses("invalid Android version", new Report("manifest").plain("package", text("test.app")).with(
                    new Report("uses-sdk").android("minSdkVersion", sdk[0]).android("targetSdkVersion", sdk[1])));
        refuses("component factories", new Report("manifest").plain("package", text("test.app")).with(new Report("uses-sdk").android("targetSdkVersion", "27"),
                application().android("appComponentFactory", text("a.B"))));
    }

    static void refusesOddProviders() {
        refuses("same provider twice", app(provider(".P", "a"), provider(".P", "b")));
        refuses("repeated provider authority", app(provider(".P", "a"), provider(".Q", "b;a")));
        refuses("invalid or repeated", app(provider(".P", "a;")));
        refuses("too many provider authorities", app(provider(".P", "a".repeat(513))));
        refuses("too many provider authorities", app(provider(".P", "a;".repeat(16) + "a")));
        refuses("more than one process", app(provider(".P", "a").android("process", text("other"))));
        Report[] many = new Report[33];
        for (int i = 0; i < many.length; i++) many[i] = provider(".P" + i, "a" + i);
        refuses("too many providers", app(many));
    }

    static void readsFiles() throws Exception {
        Path folder = Files.createTempDirectory(Path.of(System.getProperty("ddb.testData")), "manifest");
        Path manifest = folder.resolve("m"), resources = folder.resolve("r");
        Files.writeString(manifest, app().toString());
        Files.writeString(resources, Report.NO_RESOURCES);
        Check.equal("test.app", Manifest.read(manifest, resources).packageName);
        Files.write(manifest, new byte[] {(byte) 0xff});
        Check.fails(CharacterCodingException.class, "", () -> Manifest.read(manifest, resources));
        Files.write(manifest, new byte[192 * 1024 + 1]);
        Check.fails(IllegalArgumentException.class, "m is too large", () -> Manifest.read(manifest, resources));
    }
}
