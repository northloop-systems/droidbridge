package android.content.res;

import android.content.res.Resources.Entry;
import android.content.res.Resources.NotFoundException;
import ddb.testing.Check;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class ResourcesTest {
    private static final int TEXT = 0x7f010001, NUMBER = 0x7f020001, FLAG = 0x7f030001, COLOR = 0x7f040001;
    private static final Map<Integer, Entry> ALL = Map.of(TEXT, new Entry("string", "a", "text"), NUMBER, new Entry("integer", "a", 5),
            FLAG, new Entry("bool", "a", true), COLOR, new Entry("color", "a", null));

    static void hasValuesOfEachType() {
        Resources resources = new Resources("test.app", ALL);
        Check.equal(List.of("text", "text", 5, true), List.of(resources.getString(TEXT), resources.getText(TEXT), resources.getInteger(NUMBER), resources.getBoolean(FLAG)));
        Check.equal("test.app:color/a", resources.getResourceName(COLOR));
        Check.equal(List.of("test.app", "color", "a"), List.of(resources.getResourcePackageName(COLOR), resources.getResourceTypeName(COLOR), resources.getResourceEntryName(COLOR)));
        Check.fails(NotFoundException.class, "no resource 0x7f010002", () -> resources.getString(0x7f010002));
        Check.fails(NotFoundException.class, "0x7f020001 is not a readable String", () -> resources.getString(NUMBER));
        Check.fails(NotFoundException.class, "is not a readable Integer", () -> resources.getInteger(COLOR));
    }

    static void findsNames() {
        Resources resources = new Resources("test.app", ALL);
        Check.equal(TEXT, resources.getIdentifier("a", "string", "test.app"));
        Check.equal(NUMBER, resources.getIdentifier("integer/a", "string", "test.app"));
        Check.equal(FLAG, resources.getIdentifier("test.app:bool/a", null, null));
        Check.equal(COLOR, resources.getIdentifier("test.app:a", "color", "other"));
        for (String none : new String[] {null, "", "b", "other:string/a", "x".repeat(513)}) Check.equal(0, resources.getIdentifier(none, "string", "test.app"));
        Check.equal(0, resources.getIdentifier("a", "string", null));
    }

    static void refusesWhatCannotBe() {
        Check.fails(IllegalArgumentException.class, "another type", () -> new Entry("string", "a", 5));
        Check.fails(IllegalArgumentException.class, "another type", () -> new Entry("color", "a", 5));
        Check.fails(NullPointerException.class, "type", () -> new Entry(null, "a", null));
        Check.fails(NullPointerException.class, "name", () -> new Entry("string", null, null));
        Check.fails(NullPointerException.class, "package name", () -> new Resources(null, ALL));
        Check.fails(IllegalArgumentException.class, "invalid or duplicate", () -> new Resources("a", Map.of(0x01010001, new Entry("string", "a", null))));
        Map<Integer, Entry> twice = new HashMap<>(ALL);
        twice.put(0x7f010002, new Entry("string", "a", null));
        Check.fails(IllegalArgumentException.class, "invalid or duplicate", () -> new Resources("a", twice));
    }

    static void theSizeIsTheWindows() {
        Resources wide = new Resources("a", Map.of(), "1920x1080"), high = new Resources("a", Map.of(), "600x800");
        Check.equal(1920, wide.getDisplayMetrics().widthPixels);
        Configuration configuration = wide.getConfiguration();
        Check.equal(List.of(1920, 1080, 1080, 160, Configuration.ORIENTATION_LANDSCAPE, 1f), List.of(configuration.screenWidthDp, configuration.screenHeightDp,
                configuration.smallestScreenWidthDp, configuration.densityDpi, configuration.orientation, configuration.fontScale));
        Check.equal(Configuration.ORIENTATION_PORTRAIT, high.getConfiguration().orientation);
        for (String wrong : new String[] {"", "1x", "1x2x3", "0x5", "5x2049", "axb"})
            Check.fails(IllegalArgumentException.class, "", () -> new Resources("a", Map.of(), wrong));
    }

    static void themesHaveNothing() {
        TypedArray attributes = new Resources("a", Map.of()).newTheme().obtainStyledAttributes(new int[] {1});
        Check.that(attributes.getBoolean(0, true) && !attributes.getBoolean(0, false), "always what the app wants without one");
        attributes.recycle();
    }
}
