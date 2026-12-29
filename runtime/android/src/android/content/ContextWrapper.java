package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;

/** Passes everything on to the context that it was given. */
public class ContextWrapper extends Context {
    private Context base;

    public ContextWrapper(Context base) { this.base = base; }

    protected void attachBaseContext(Context context) {
        if (context == null || base != null) throw new IllegalStateException("no context, or already attached");
        base = context;
    }

    public Context getBaseContext() { return base; }

    private Context attached() {
        if (base == null) throw new IllegalStateException("context not attached");
        return base;
    }

    @Override public File getFilesDir() { return attached().getFilesDir(); }
    @Override public File getCacheDir() { return attached().getCacheDir(); }
    @Override public FileInputStream openFileInput(String name) throws FileNotFoundException {
        return attached().openFileInput(name);
    }
    @Override public FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException {
        return attached().openFileOutput(name, mode);
    }
    @Override public SharedPreferences getSharedPreferences(String name, int mode) {
        return attached().getSharedPreferences(name, mode);
    }

    @Override public Context getApplicationContext() { return attached().getApplicationContext(); }
    @Override public String getPackageName() { return attached().getPackageName(); }
    @Override public ApplicationInfo getApplicationInfo() { return attached().getApplicationInfo(); }
    @Override public ClassLoader getClassLoader() { return attached().getClassLoader(); }
    @Override public PackageManager getPackageManager() { return attached().getPackageManager(); }
    @Override public Resources getResources() { return attached().getResources(); }
    @Override public AssetManager getAssets() { return attached().getAssets(); }
    @Override public Object getSystemService(String name) { return attached().getSystemService(name); }
}
