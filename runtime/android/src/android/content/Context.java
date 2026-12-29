package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.database.DatabaseErrorHandler;
import android.database.sqlite.SQLiteDatabase;
import android.media.AudioManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.telephony.TelephonyManager;
import android.util.AttributeSet;
import android.view.WindowManager;
import ddb.runtime.Broadcasts;
import ddb.runtime.Screens;
import ddb.runtime.SystemServices;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.util.concurrent.Executor;

/** What an app can ask about itself and its surroundings. */
public abstract class Context {
    public static final String AUDIO_SERVICE = "audio";
    public static final String CLIPBOARD_SERVICE = "clipboard";
    public static final String TELEPHONY_SERVICE = "phone";
    public static final String WINDOW_SERVICE = "window";
    public static final int MODE_PRIVATE = 0;
    public static final int MODE_APPEND = 0x8000;

    private Resources.Theme theme;
    private final ContentResolver resolver = new ContentResolver();
    private final AudioManager audio = new AudioManager();
    private final ClipboardManager clipboard = new ClipboardManager();
    private final TelephonyManager phone = new TelephonyManager();
    private final SystemServices services = new SystemServices();

    public abstract Context getApplicationContext();
    public abstract String getPackageName();
    public abstract ApplicationInfo getApplicationInfo();
    public abstract ClassLoader getClassLoader();
    public abstract PackageManager getPackageManager();
    public abstract Resources getResources();
    public abstract AssetManager getAssets();

    public abstract File getFilesDir();
    public abstract File getCacheDir();
    public abstract FileInputStream openFileInput(String name) throws FileNotFoundException;
    public abstract FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException;
    public abstract SharedPreferences getSharedPreferences(String name, int mode);

    /** The folder with all of the app's files. */
    public File getDataDir() { return getFilesDir().getParentFile(); }
    public File getDir(String name, int mode) { return made(new File(getDataDir(), "app_" + name)); }
    public File getNoBackupFilesDir() { return made(new File(getDataDir(), "no_backup")); }
    public File getCodeCacheDir() { return made(new File(getDataDir(), "code_cache")); }
    public File getFileStreamPath(String name) { return new File(getFilesDir(), name); }
    public File getDatabasePath(String name) { return new File(made(new File(getDataDir(), "databases")), name); }
    public SQLiteDatabase openOrCreateDatabase(String name, int mode, SQLiteDatabase.CursorFactory factory) {
        return SQLiteDatabase.openOrCreateDatabase(getDatabasePath(name), factory);
    }
    public SQLiteDatabase openOrCreateDatabase(String name, int mode, SQLiteDatabase.CursorFactory factory, DatabaseErrorHandler handler) {
        return openOrCreateDatabase(name, mode, factory);
    }
    /** All of it can be read as soon as the app starts. */
    public Context createDeviceProtectedStorageContext() { return this; }
    public boolean isDeviceProtectedStorage() { return false; }
    public String[] fileList() { return getFilesDir().list(); }
    public boolean deleteFile(String name) { return getFileStreamPath(name).delete(); }
    /** What Android keeps on its shared storage has a folder of its own here, which only the app sees. */
    private File external(String kind) { return made(new File(getDataDir(), "external/" + kind)); }
    public File getExternalFilesDir(String type) { return type == null ? external("files") : made(new File(external("files"), type)); }
    public File[] getExternalFilesDirs(String type) { return new File[] {getExternalFilesDir(type)}; }
    public File getExternalCacheDir() { return external("cache"); }
    public File[] getExternalCacheDirs() { return new File[] {getExternalCacheDir()}; }
    public File getObbDir() { return external("obb"); }
    public File[] getObbDirs() { return new File[] {getObbDir()}; }
    public File[] getExternalMediaDirs() { return new File[] {external("media")}; }
    private static File made(File folder) {
        // If that does not work, the app finds out when it uses the folder.
        folder.mkdirs();
        return folder;
    }
    public String getPackageCodePath() { return getApplicationInfo().sourceDir; }
    public String getPackageResourcePath() { return getApplicationInfo().sourceDir; }

    public final String getString(int id) { return getResources().getString(id); }
    public final CharSequence getText(int id) { return getResources().getText(id); }
    public Resources.Theme getTheme() {
        if (theme == null) theme = getResources().newTheme();
        return theme;
    }
    public void setTheme(int style) { getTheme().applyStyle(style, true); }
    public final TypedArray obtainStyledAttributes(int[] attributes) { return getTheme().obtainStyledAttributes(attributes); }
    public final TypedArray obtainStyledAttributes(int style, int[] attributes) { return getTheme().obtainStyledAttributes(style, attributes); }
    public final TypedArray obtainStyledAttributes(AttributeSet set, int[] attributes) { return obtainStyledAttributes(set, attributes, 0, 0); }
    public final TypedArray obtainStyledAttributes(AttributeSet set, int[] attributes, int style, int resource) {
        return getTheme().obtainStyledAttributes(set, attributes, style, resource);
    }
    public ContentResolver getContentResolver() { return resolver; }

    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter) { return registerReceiver(receiver, filter, null, null); }
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, int flags) { return registerReceiver(receiver, filter); }
    /** Null, as there is no intent that stays. */
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, String permission, Handler handler) {
        Broadcasts.listen(this, receiver, filter, handler);
        return null;
    }
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, String permission, Handler handler, int flags) {
        return registerReceiver(receiver, filter, permission, handler);
    }
    public void unregisterReceiver(BroadcastReceiver receiver) { Broadcasts.stop(receiver); }
    public void sendBroadcast(Intent intent) { Broadcasts.send(intent); }
    public void sendBroadcast(Intent intent, String permission) { sendBroadcast(intent); }

    /** Another Activity of the app. Those of other apps are not there. */
    public void startActivity(Intent intent) { Screens.open(intent, null, -1); }
    public void startActivity(Intent intent, Bundle options) { startActivity(intent); }

    public Looper getMainLooper() { return Looper.getMainLooper(); }
    public Executor getMainExecutor() {
        Handler main = new Handler(getMainLooper());
        return main::post;
    }
    /** The window keeps its size, the language stays and there is memory enough, so nothing is told. */
    public void registerComponentCallbacks(ComponentCallbacks listener) { }
    public void unregisterComponentCallbacks(ComponentCallbacks listener) { }

    public int checkSelfPermission(String permission) { return getPackageManager().checkPermission(permission, getPackageName()); }
    public int checkCallingOrSelfPermission(String permission) { return checkSelfPermission(permission); }
    /** Nobody but the app itself is there to be asked about. */
    public int checkPermission(String permission, int process, int user) { return checkSelfPermission(permission); }

    public Object getSystemService(String name) {
        switch (name) {
            case AUDIO_SERVICE: return audio;
            case CLIPBOARD_SERVICE: return clipboard;
            case TELEPHONY_SERVICE: return phone;
            default: return services.find(this, name);
        }
    }
    /** Null if there is no such service, as in Android. */
    public final <T> T getSystemService(Class<T> type) {
        String name = getSystemServiceName(type);
        return name == null ? null : type.cast(getSystemService(name));
    }
    public String getSystemServiceName(Class<?> type) {
        if (type == AudioManager.class) return AUDIO_SERVICE;
        if (type == ClipboardManager.class) return CLIPBOARD_SERVICE;
        if (type == TelephonyManager.class) return TELEPHONY_SERVICE;
        if (type == WindowManager.class) return WINDOW_SERVICE;
        return SystemServices.name(type);
    }
}
