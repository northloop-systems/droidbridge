package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;

/** Process-local subset of the Android context contract. */
public abstract class Context {
    public abstract Context getApplicationContext();
    public abstract String getPackageName();
    public abstract ApplicationInfo getApplicationInfo();
    public abstract ClassLoader getClassLoader();
    public abstract PackageManager getPackageManager();
    public abstract Resources getResources();
    public abstract AssetManager getAssets();

    public final String getString(int id) { return getResources().getString(id); }
    public final CharSequence getText(int id) { return getResources().getText(id); }

    public Object getSystemService(String name) {
        throw new UnsupportedOperationException("Android system services are not available in the DDB managed process");
    }
}
