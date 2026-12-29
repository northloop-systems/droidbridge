package android.provider;

import android.content.ContentResolver;
import android.net.Uri;

/** What is set on a phone. Here nearly nothing is, so apps get what they expect without it. */
public final class Settings {
    private Settings() { }

    public static class SettingNotFoundException extends android.util.AndroidException {
        private static final long serialVersionUID = 1L;
        public SettingNotFoundException(String name) { super(name); }
    }

    /** A table of the phone's settings. */
    public static class NameValueTable { }

    public static final class System extends NameValueTable {
        public static final String ACCELEROMETER_ROTATION = "accelerometer_rotation";
        public static final Uri CONTENT_URI = Uri.parse("content://settings/system");

        private System() { }

        /** The screen does not turn. */
        public static String getString(ContentResolver resolver, String name) { return ACCELEROMETER_ROTATION.equals(name) ? "0" : null; }
        public static int getInt(ContentResolver resolver, String name, int fallback) { return number(getString(resolver, name), fallback); }
        public static int getInt(ContentResolver resolver, String name) throws SettingNotFoundException { return number(getString(resolver, name), name); }
        public static Uri getUriFor(String name) { return CONTENT_URI; }
    }

    public static final class Secure extends NameValueTable {
        public static final String ANDROID_ID = "android_id";
        public static final Uri CONTENT_URI = Uri.parse("content://settings/secure");

        private static volatile String id;

        private Secure() { }

        /** Android makes one up for each app too. */
        public static void ddbSetId(String value) { id = value; }

        public static String getString(ContentResolver resolver, String name) { return ANDROID_ID.equals(name) ? id : null; }
        public static int getInt(ContentResolver resolver, String name, int fallback) { return fallback; }
        public static int getInt(ContentResolver resolver, String name) throws SettingNotFoundException { return number(null, name); }
        public static Uri getUriFor(String name) { return CONTENT_URI; }
    }

    public static final class Global extends NameValueTable {
        public static final Uri CONTENT_URI = Uri.parse("content://settings/global");

        private Global() { }

        public static String getString(ContentResolver resolver, String name) { return null; }
        public static int getInt(ContentResolver resolver, String name, int fallback) { return fallback; }
        public static float getFloat(ContentResolver resolver, String name, float fallback) { return fallback; }
        public static int getInt(ContentResolver resolver, String name) throws SettingNotFoundException { return number(null, name); }
        public static Uri getUriFor(String name) { return CONTENT_URI; }
    }

    private static int number(String value, int fallback) { return value == null ? fallback : Integer.parseInt(value); }
    private static int number(String value, String name) throws SettingNotFoundException {
        if (value == null) throw new SettingNotFoundException(name);
        return Integer.parseInt(value);
    }
}
