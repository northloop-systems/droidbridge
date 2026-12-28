package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;

/** Process-local subset of the Android context contract. */
public abstract class Context {
    private final Resources.Theme theme = new Resources.Theme();
    public Resources.Theme getTheme() { return theme; }
    public static final String WINDOW_SERVICE = "window";
    public static final int MODE_PRIVATE = 0;
    public static final int MODE_APPEND = 0x8000;

    public abstract File getFilesDir();
    public abstract File getCacheDir();
    public abstract FileInputStream openFileInput(String name) throws FileNotFoundException;
    public abstract FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException;
    public abstract SharedPreferences getSharedPreferences(String name, int mode);

    public abstract Context getApplicationContext();
    public abstract String getPackageName();
    public abstract ApplicationInfo getApplicationInfo();
    public abstract ClassLoader getClassLoader();
    public abstract PackageManager getPackageManager();
    public abstract Resources getResources();
    public abstract AssetManager getAssets();

    public final String getString(int id) { return getResources().getString(id); }
    public final CharSequence getText(int id) { return getResources().getText(id); }

    private final android.telephony.TelephonyManager phone = new android.telephony.TelephonyManager();
    private final ClipboardManager clipboard = new ClipboardManager();
    private final android.media.AudioManager audio = new android.media.AudioManager();
    private final ContentResolver resolver = new ContentResolver();
    public ContentResolver getContentResolver() { return resolver; }
    public Object getSystemService(String name) {
        System.err.println("Probe service: " + name);
        if ("phone".equals(name)) return phone;
        if ("clipboard".equals(name)) return clipboard;
        if ("audio".equals(name)) return audio;
        throw new UnsupportedOperationException("Android system services are not available in the DDB managed process");
    }
}
