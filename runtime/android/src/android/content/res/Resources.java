package android.content.res;

import android.util.DisplayMetrics;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;

/** The app's strings, numbers and booleans in their default form, and the size of the window. */
public class Resources {
    /** The largest side of a window, which the bridge and libandroid.so check too. */
    public static final int DDB_MAX_DIMENSION = 2048;
    /** The launcher picks the window's size as WIDTHxHEIGHT. */
    private static final String SIZE_PROPERTY = "ddb.display";
    private static final int APP_PACKAGE = 0x7f;
    private static final int MAX_NAME = 512;

    private final String packageName;
    private final Map<Integer, Entry> entries;
    private final Map<String, Integer> names;
    private final int width;
    private final int height;

    /** No attribute of a theme is known. */
    public static final class Theme {
        public TypedArray obtainStyledAttributes(int[] attributes) { return new TypedArray(); }
    }

    public static class NotFoundException extends RuntimeException {
        private static final long serialVersionUID = 1L;
        public NotFoundException(String message) { super(message); }
    }

    /** One resource. Its value is null if it is of another type, or not understood. */
    public static final class Entry {
        private final String type;
        private final String name;
        private final Object value;

        public Entry(String type, String name, Object value) {
            this.type = Objects.requireNonNull(type, "type");
            this.name = Objects.requireNonNull(name, "name");
            this.value = value;
            if (value != null && !((type.equals("string") && value instanceof String)
                    || (type.equals("integer") && value instanceof Integer)
                    || (type.equals("bool") && value instanceof Boolean)))
                throw new IllegalArgumentException("resource value of another type");
        }
    }

    public Resources(String packageName, Map<Integer, Entry> entries) {
        this(packageName, entries, System.getProperty(SIZE_PROPERTY, "1280x720"));
    }

    Resources(String packageName, Map<Integer, Entry> entries, String size) {
        this.packageName = Objects.requireNonNull(packageName, "package name");
        this.entries = Map.copyOf(entries);
        Map<String, Integer> index = new HashMap<>();
        entries.forEach((id, entry) -> {
            if (id >>> 24 != APP_PACKAGE || index.putIfAbsent(entry.type + "/" + entry.name, id) != null)
                throw new IllegalArgumentException("invalid or duplicate resource");
        });
        names = index;
        String[] sides = size.split("x", -1);
        if (sides.length != 2) throw new IllegalArgumentException("window size " + size);
        width = side(sides[0]);
        height = side(sides[1]);
    }

    private static int side(String text) {
        int side = Integer.parseInt(text);
        if (side < 1 || side > DDB_MAX_DIMENSION) throw new IllegalArgumentException("window size of " + side);
        return side;
    }

    public String getString(int id) { return value(id, String.class); }
    public CharSequence getText(int id) { return getString(id); }
    public int getInteger(int id) { return value(id, Integer.class); }
    public boolean getBoolean(int id) { return value(id, Boolean.class); }

    public String getResourcePackageName(int id) { entry(id); return packageName; }
    public String getResourceTypeName(int id) { return entry(id).type; }
    public String getResourceEntryName(int id) { return entry(id).name; }
    public String getResourceName(int id) {
        Entry entry = entry(id);
        return packageName + ":" + entry.type + "/" + entry.name;
    }

    /** The resource called [PACKAGE:][TYPE/]NAME, or 0. */
    public int getIdentifier(String name, String defType, String defPackage) {
        if (name == null || name.isEmpty() || name.length() > MAX_NAME) return 0;
        int colon = name.indexOf(':');
        String owner = colon < 0 ? defPackage : name.substring(0, colon);
        String rest = name.substring(colon + 1);
        if (!packageName.equals(owner)) return 0;
        return names.getOrDefault(rest.contains("/") ? rest : defType + "/" + rest, 0);
    }

    /** One pixel of the window is one of Android's units. */
    public DisplayMetrics getDisplayMetrics() {
        DisplayMetrics metrics = new DisplayMetrics();
        metrics.widthPixels = width;
        metrics.heightPixels = height;
        metrics.densityDpi = DisplayMetrics.DENSITY_DEFAULT;
        metrics.xdpi = metrics.ydpi = metrics.densityDpi;
        metrics.density = metrics.scaledDensity = 1f;
        return metrics;
    }
    public Configuration getConfiguration() {
        Configuration configuration = new Configuration();
        configuration.densityDpi = DisplayMetrics.DENSITY_DEFAULT;
        configuration.screenWidthDp = width;
        configuration.screenHeightDp = height;
        configuration.smallestScreenWidthDp = Math.min(width, height);
        configuration.orientation = width > height ? Configuration.ORIENTATION_LANDSCAPE : Configuration.ORIENTATION_PORTRAIT;
        return configuration;
    }

    /** The value of any type, or null if there is none. */
    public Object ddbValue(int id) {
        Entry entry = entries.get(id);
        return entry == null ? null : entry.value;
    }

    private Entry entry(int id) {
        Entry entry = entries.get(id);
        if (entry == null) throw new NotFoundException("no resource 0x" + Integer.toHexString(id));
        return entry;
    }
    private <T> T value(int id, Class<T> type) {
        Object value = entry(id).value;
        if (!type.isInstance(value))
            throw new NotFoundException("resource 0x" + Integer.toHexString(id) + " is not a readable " + type.getSimpleName());
        return type.cast(value);
    }
}
