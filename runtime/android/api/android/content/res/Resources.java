package android.content.res;

import android.util.DisplayMetrics;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;

/** Immutable snapshot of admitted scalar resources for the package's default configuration. */
public class Resources {
    public static final class Theme {
        public TypedArray obtainStyledAttributes(int[] ids) { return new TypedArray(); }
    }
    /** Largest display edge the window, Surface and native window accept. */
    public static final int DDB_MAX_DIMENSION = 2048;
    private int width = 32, height = 24;

    {
        // The launcher picks the display size as WIDTHxHEIGHT.
        String size = System.getProperty("ddb.display");
        if (size != null) {
            String[] edges = size.split("x", -1);
            if (edges.length != 2) throw new IllegalArgumentException("display size");
            ddbResize(Integer.parseInt(edges[0]), Integer.parseInt(edges[1]));
        }
    }

    public final void ddbResize(int w, int h) {
        if (w < 1 || h < 1 || w > DDB_MAX_DIMENSION || h > DDB_MAX_DIMENSION) throw new IllegalArgumentException("display bounds");
        width = w;
        height = h;
    }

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
        Configuration config = new Configuration();
        config.densityDpi = DisplayMetrics.DENSITY_DEFAULT;
        config.screenWidthDp = width;
        config.screenHeightDp = height;
        config.smallestScreenWidthDp = Math.min(width, height);
        config.orientation = width > height ? Configuration.ORIENTATION_LANDSCAPE : Configuration.ORIENTATION_PORTRAIT;
        return config;
    }

    private final String packageName;
    private final Map<Integer, Entry> entries;
    private final Map<String, Integer> names;

    /** DDB construction record, not part of the public Android API. */
    public static final class Entry {
        private final String type;
        private final String name;
        private final Object value;
        public Entry(String type, String name, Object value) {
            this.type = Objects.requireNonNull(type);
            this.name = Objects.requireNonNull(name);
            this.value = value;
            if (value != null && !((type.equals("string") && value instanceof String)
                    || (type.equals("integer") && value instanceof Integer)
                    || (type.equals("bool") && value instanceof Boolean)))
                throw new IllegalArgumentException("resource value does not match its declared scalar type");
        }
    }

    public Resources(String packageName, Map<Integer, Entry> entries) {
        this.packageName = Objects.requireNonNull(packageName);
        this.entries = Map.copyOf(entries);
        Map<String, Integer> index = new LinkedHashMap<>();
        entries.forEach((id, entry) -> {
            if ((id >>> 24) != 0x7f || index.putIfAbsent(entry.type + "/" + entry.name, id) != null)
                throw new IllegalArgumentException("invalid or duplicate local resource");
        });
        names = Map.copyOf(index);
    }

    public String getString(int id) { return value(id, String.class, "string"); }
    public CharSequence getText(int id) { return getString(id); }
    public int getInteger(int id) { return value(id, Integer.class, "integer"); }
    public boolean getBoolean(int id) { return value(id, Boolean.class, "bool"); }

    public String getResourcePackageName(int id) { entry(id); return packageName; }
    public String getResourceEntryName(int id) { return entry(id).name; }
    public String getResourceTypeName(int id) { return entry(id).type; }
    public String getResourceName(int id) {
        Entry e = entry(id);
        return packageName + ":" + e.type + "/" + e.name;
    }
    public int getIdentifier(String name, String defType, String defPackage) {
        if (name == null || name.isEmpty() || name.length() > 512) return 0;
        int colon = name.indexOf(':');
        if (colon >= 0) {
            defPackage = name.substring(0, colon);
            name = name.substring(colon + 1);
        }
        if (!packageName.equals(defPackage)) return 0;
        if (!name.contains("/")) {
            if (defType == null || defType.isEmpty()) return 0;
            name = defType + "/" + name;
        }
        return names.getOrDefault(name, 0);
    }

    private Entry entry(int id) {
        Entry e = entries.get(id);
        if (e == null) throw missing(id, "unknown");
        return e;
    }

    private <T> T value(int id, Class<T> expected, String type) {
        Entry e = entry(id);
        if (!expected.isInstance(e.value)) throw missing(id, "no supported default " + type);
        return expected.cast(e.value);
    }

    private static NotFoundException missing(int id, String reason) {
        return new NotFoundException(reason + " resource 0x" + Integer.toHexString(id));
    }

    public static class NotFoundException extends RuntimeException {
        private static final long serialVersionUID = 1L;
        public NotFoundException(String message) { super(message); }
    }
}
