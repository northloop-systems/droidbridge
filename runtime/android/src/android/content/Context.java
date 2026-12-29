package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import android.media.AudioManager;
import android.telephony.TelephonyManager;
import ddb.runtime.SystemServices;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;

/** What an app can ask about itself and its surroundings. */
public abstract class Context {
    public static final String AUDIO_SERVICE = "audio";
    public static final String CLIPBOARD_SERVICE = "clipboard";
    public static final String TELEPHONY_SERVICE = "phone";
    public static final String WINDOW_SERVICE = "window";
    public static final int MODE_PRIVATE = 0;
    public static final int MODE_APPEND = 0x8000;

    private final Resources.Theme theme = new Resources.Theme();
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

    public final String getString(int id) { return getResources().getString(id); }
    public final CharSequence getText(int id) { return getResources().getText(id); }
    public Resources.Theme getTheme() { return theme; }
    public ContentResolver getContentResolver() { return resolver; }

    public Object getSystemService(String name) {
        switch (name) {
            case AUDIO_SERVICE: return audio;
            case CLIPBOARD_SERVICE: return clipboard;
            case TELEPHONY_SERVICE: return phone;
            default: return services.find(name);
        }
    }
}
