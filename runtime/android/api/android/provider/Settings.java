package android.provider;
public final class Settings {
    public static final class System {
        public static int getInt(android.content.ContentResolver resolver, String name, int fallback) {
            return "accelerometer_rotation".equals(name) ? 0 : fallback;
        }
        public static android.net.Uri getUriFor(String name) { return CONTENT_URI; }
        public static final android.net.Uri CONTENT_URI = new android.net.Uri() {
            public String toString() { return "content://settings/system"; }
        };
    }
}
