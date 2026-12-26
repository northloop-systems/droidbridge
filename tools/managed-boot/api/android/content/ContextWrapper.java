package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;

public class ContextWrapper extends Context {
    private Context base;

    public ContextWrapper(Context base) { this.base = base; }

    protected void attachBaseContext(Context context) {
        if (context == null || base != null) throw new IllegalStateException("context already attached or absent");
        base = context;
    }

    public Context getBaseContext() { return base; }

    private Context attached() {
        if (base == null) throw new IllegalStateException("context not attached");
        return base;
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
