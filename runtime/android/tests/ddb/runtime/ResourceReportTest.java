package ddb.runtime;

import android.content.res.Resources;
import ddb.testing.Check;

final class ResourceReportTest {
    private static Resources parse(String... lines) { return ResourceReport.parse("test.app", Report.resources(lines)); }
    private static String[] resource(int id, String name, String value) {
        return new String[] {"    resource 0x7f0100" + String.format("%02x", id) + " " + name, "      () " + value};
    }
    private static String[] all(String[]... parts) {
        return java.util.Arrays.stream(parts).flatMap(java.util.Arrays::stream).toArray(String[]::new);
    }

    static void readsValues() {
        Resources found = parse(all(resource(1, "string/a", "\"text\""), resource(2, "integer/b", "-5"), resource(3, "integer/c", "0xff"),
                resource(4, "bool/d", "true"), resource(5, "bool/e", "false"), resource(6, "color/f", "#ffffff"), resource(7, "string/g PUBLIC", "\"\"")));
        Check.equal("text", found.getString(0x7f010001));
        Check.equal(-5, found.getInteger(0x7f010002));
        Check.equal(255, found.getInteger(0x7f010003));
        Check.equal(true, found.getBoolean(0x7f010004));
        Check.equal(false, found.getBoolean(0x7f010005));
        Check.equal(null, found.ddbValue(0x7f010006));
        Check.equal("", found.getString(0x7f010007));
        Check.equal(0x7f010006, found.getIdentifier("f", "color", "test.app"));
    }

    static void whatIsUnreadableIsThereWithoutValue() {
        Resources found = parse(all(resource(1, "string/a", "\"back\\slash\""), resource(2, "string/b", "text"), resource(3, "integer/c", "99999999999"),
                resource(4, "integer/d", "9999999999"), resource(5, "bool/e", "yes"), resource(6, "string/f", "\"one"), new String[] {"two\""},
                resource(7, "string/g", "\"" + "x".repeat(4096) + "\""), new String[] {"    resource 0x7f010008 string/h", "      (de) \"nur\""}));
        for (int id = 1; id <= 8; id++) Check.equal(null, found.ddbValue(0x7f010000 + id));
        Check.equal("string", found.getResourceTypeName(0x7f010008));
    }

    static void followsReferences() {
        Resources found = parse(all(resource(1, "string/a", "\"end\""), resource(2, "string/b", "@0x7f010001"), resource(3, "string/c", "@string/b"),
                resource(4, "string/d", "@test.app:string/c"), resource(5, "string/loop", "@string/loop"), resource(6, "string/none", "@string/missing"),
                resource(7, "integer/other", "@string/a"), resource(8, "string/foreign", "@android:string/ok")));
        for (int id = 1; id <= 4; id++) Check.equal("end", found.getString(0x7f010000 + id));
        for (int id = 5; id <= 8; id++) Check.equal(null, found.ddbValue(0x7f010000 + id));
    }

    static void readsOnlyTheAppsOwnPackage() {
        String other = "Package name=other id=02\n    resource 0x02010001 string/x\n      () \"x\"\n";
        Resources found = ResourceReport.parse("test.app", "Binary APK\n" + other + "Package name=test.app id=7f\n"
                + "    resource 0x7f010001 string/a\n      () \"a\"\n    resource something new\n      () \"b\"\n" + other);
        Check.equal("a", found.getString(0x7f010001));
        Check.equal(null, found.ddbValue(0x02010001));
    }

    static void refusesWhatCannotBe() {
        Check.fails(IllegalArgumentException.class, "unknown format", () -> ResourceReport.parse("test.app", "Text\n"));
        Check.fails(IllegalArgumentException.class, "twice", () -> ResourceReport.parse("test.app", "Binary APK\n" + "Package name=test.app id=7f\n".repeat(2)));
        Check.fails(IllegalArgumentException.class, "repeated", () -> parse(all(resource(1, "string/a", "\"a\""), resource(1, "string/b", "\"a\""))));
        Check.fails(IllegalArgumentException.class, "repeated", () -> parse(all(resource(1, "string/a", "\"a\""), resource(2, "string/a", "\"a\""))));
        Check.fails(IllegalArgumentException.class, "two default values", () -> parse(all(resource(1, "string/a", "\"a\""), new String[] {"      () \"b\""})));
        String[] many = new String[16385];
        for (int i = 0; i < many.length; i++) many[i] = String.format("    resource 0x7f01%04x string/n%d", i, i);
        Check.fails(IllegalArgumentException.class, "too many", () -> parse(many));
    }
}
