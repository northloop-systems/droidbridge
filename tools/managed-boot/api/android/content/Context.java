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
    public static final String WINDOW_SERVICE = "window";
    public static final int BIND_AUTO_CREATE = 1;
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

    public boolean bindService(Intent service, ServiceConnection connection, int flags) {
        return ddbBindService(this, service, connection, flags);
    }
    public void unbindService(ServiceConnection connection) { ddbUnbindService(this, connection); }
    // The managed ProcessContext validates the exact supplied active component; wrappers preserve identity.
    public boolean ddbBindService(Context caller, Intent service, ServiceConnection connection, int flags) {
        throw new UnsupportedOperationException("local service binding unavailable");
    }
    public void ddbUnbindService(Context caller, ServiceConnection connection) {
        throw new UnsupportedOperationException("local service binding unavailable");
    }
    public void ddbDispatchLocalServices(Context caller) { }

    public Object getSystemService(String name) {
        throw new UnsupportedOperationException("Android system services are not available in the DDB managed process");
    }
}
