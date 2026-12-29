package android.os;

import java.io.File;

/** What Android calls the shared storage. An app only gets a folder of its own there. */
public class Environment {
    public static final String MEDIA_MOUNTED = "mounted";
    public static final String MEDIA_UNKNOWN = "unknown";
    public static String DIRECTORY_DOCUMENTS = "Documents";
    public static String DIRECTORY_DOWNLOADS = "Download";
    public static String DIRECTORY_MUSIC = "Music";
    public static String DIRECTORY_PICTURES = "Pictures";

    private static volatile File shared = new File("/sdcard");

    public Environment() { }

    /** For the runtime, before the app starts. */
    public static void ddbSetStorage(File folder) { shared = folder; }

    public static File getExternalStorageDirectory() { return shared; }
    public static File getExternalStoragePublicDirectory(String type) { return new File(shared, type); }
    public static String getExternalStorageState() { return MEDIA_MOUNTED; }
    public static String getExternalStorageState(File path) { return path.toPath().startsWith(shared.toPath()) ? MEDIA_MOUNTED : MEDIA_UNKNOWN; }
    public static boolean isExternalStorageEmulated() { return true; }
    public static boolean isExternalStorageRemovable() { return false; }
    public static File getDataDirectory() { return new File("/data"); }
    public static File getRootDirectory() { return new File("/system"); }
}
