package ddb.runtime;

import java.util.ArrayList;
import java.util.List;

/** Writes a manifest as aapt2 would print it. */
public final class Report {
    static final String ANDROID = "http://schemas.android.com/apk/res/android:";
    private final String tag;
    private final List<String> attributes = new ArrayList<>();
    private final List<Report> children = new ArrayList<>();

    Report(String tag) { this.tag = tag; }

    /** An attribute of Android, with the value as in the report. */
    Report android(String name, String raw) { return plain(ANDROID + name + "(0x01010003)", raw); }
    Report plain(String name, String raw) {
        attributes.add(name + "=" + raw);
        return this;
    }
    Report with(Report... more) {
        children.addAll(List.of(more));
        return this;
    }
    static String text(String value) { return "\"" + value + "\""; }

    static Report named(String tag, String name) { return new Report(tag).android("name", text(name)); }
    static Report metadata(String name, String raw) { return named("meta-data", name).android("value", raw); }
    static Report provider(String name, String authorities) { return named("provider", name).android("authorities", text(authorities)); }

    static Report launcher() {
        return new Report("intent-filter").with(named("action", "android.intent.action.MAIN"), named("category", "android.intent.category.LAUNCHER"));
    }
    static Report activity(String name) { return named("activity", name).android("exported", "true").with(launcher()); }

    /** The smallest one that works, with more in it. */
    static Report appWith(Report application) {
        return new Report("manifest").plain("package", text("test.app")).with(new Report("uses-sdk").android("targetSdkVersion", "35"), application);
    }
    static Report app(Report... inApplication) { return appWith(new Report("application").with(activity(".Main")).with(inApplication)); }

    @Override public String toString() {
        StringBuilder out = new StringBuilder("N: android=http://schemas.android.com/apk/res/android (line=1)\n");
        print(out, 0);
        return out.toString();
    }
    private void print(StringBuilder out, int depth) {
        out.append(" ".repeat(2 + 4 * depth)).append("E: ").append(tag).append(" (line=1)\n");
        for (String attribute : attributes) out.append(" ".repeat(4 + 4 * depth)).append("A: ").append(attribute).append('\n');
        for (Report child : children) child.print(out, depth + 1);
    }

    static final String NO_RESOURCES = "Binary APK\n";
    static String resources(String... lines) { return "Binary APK\nPackage name=test.app id=7f\n  type all id=01 entryCount=9\n" + String.join("\n", lines) + "\n"; }
    static Manifest read(Report report, String... resources) { return new Manifest(report.toString(), resources(resources)); }
}
