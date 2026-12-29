package android.content.res;

import android.util.AttributeSet;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import ddb.runtime.BinaryXml;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Collections;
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
    private PackedFiles files = path -> { throw new IOException("the app's files are not here"); };

    /** Where the files that are resources come from. */
    public interface PackedFiles { byte[] read(String path) throws IOException; }
    public void ddbFiles(PackedFiles source) { files = source; }

    /** The value of a resource that is a file in the APK. */
    public static final class PackedFile {
        final String path;
        public PackedFile(String path) { this.path = path; }
        @Override public String toString() { return path; }
    }

    /** No attribute of a theme is known, only those that a view has itself. */
    public final class Theme {
        Theme() { }
        public Resources getResources() { return Resources.this; }
        public TypedArray obtainStyledAttributes(int[] attributes) { return obtainAttributes(null, attributes); }
        public TypedArray obtainStyledAttributes(int style, int[] attributes) { return obtainStyledAttributes(attributes); }
        public TypedArray obtainStyledAttributes(AttributeSet set, int[] attributes, int style, int resource) { return obtainAttributes(set, attributes); }
        public void applyStyle(int style, boolean force) { }
        public void setTo(Theme other) { }
        public boolean resolveAttribute(int attribute, TypedValue out, boolean follow) { return false; }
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
            if (value != null && !(value instanceof PackedFile) && !((type.equals("string") && value instanceof String)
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

    /** Those of Android itself. Of these there is only what the screen is like. */
    public static Resources getSystem() { return Shared.OWN; }
    private static final class Shared {
        static final Resources OWN = new Resources("android", Collections.emptyMap());
    }

    public Theme newTheme() { return new Theme(); }
    public TypedArray obtainAttributes(AttributeSet set, int[] attributes) {
        TypedValue[] values = new TypedValue[attributes.length];
        if (set instanceof BinaryXml) {
            BinaryXml element = (BinaryXml) set;
            for (int i = 0; i < values.length; i++) {
                int at = attributes[i] == 0 ? -1 : element.ddbFind(attributes[i]);
                if (at >= 0) values[i] = resolve(element.ddbValue(at));
            }
        }
        return new TypedArray(this, values);
    }
    /** What it refers to, if that is known. Null for what a theme would say. */
    private TypedValue resolve(TypedValue value) {
        if (value.type == TypedValue.TYPE_ATTRIBUTE || value.type == TypedValue.TYPE_NULL) return null;
        if (value.type != TypedValue.TYPE_REFERENCE) return value;
        value.resourceId = value.data;
        Object found = ddbValue(value.resourceId);
        if (found instanceof Integer) {
            value.type = TypedValue.TYPE_INT_DEC;
            value.data = (Integer) found;
        } else if (found instanceof Boolean) {
            value.type = TypedValue.TYPE_INT_BOOLEAN;
            value.data = (Boolean) found ? 1 : 0;
        } else if (found != null) {
            value.type = TypedValue.TYPE_STRING;
            value.string = found.toString();
        }
        return value;
    }

    public String getString(int id) { return value(id, String.class); }
    public CharSequence getText(int id) { return getString(id); }
    public int getInteger(int id) { return value(id, Integer.class); }
    public boolean getBoolean(int id) { return value(id, Boolean.class); }

    public XmlResourceParser getXml(int id) { return new BinaryXml(read(id)); }
    public XmlResourceParser getLayout(int id) { return getXml(id); }
    public XmlResourceParser getAnimation(int id) { return getXml(id); }
    public InputStream openRawResource(int id) { return new ByteArrayInputStream(read(id)); }
    private byte[] read(int id) {
        PackedFile file = value(id, PackedFile.class);
        try {
            return files.read(file.path);
        } catch (IOException missing) {
            throw new NotFoundException(file.path + ": " + missing.getMessage());
        }
    }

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
