package android.provider;

import android.content.ContentResolver;
import android.net.Uri;

public final class Settings {
    private Settings() { }

    /** A table of the phone's settings. */
    public static class NameValueTable { }

    public static final class System extends NameValueTable {
        public static final String ACCELEROMETER_ROTATION = "accelerometer_rotation";
        public static final Uri CONTENT_URI = new Uri() {
            @Override public String toString() { return "content://settings/system"; }
        };

        private System() { }

        /** The screen does not turn, and nothing else is set. */
        public static int getInt(ContentResolver resolver, String name, int fallback) {
            return ACCELEROMETER_ROTATION.equals(name) ? 0 : fallback;
        }
        public static Uri getUriFor(String name) { return CONTENT_URI; }
    }
}
