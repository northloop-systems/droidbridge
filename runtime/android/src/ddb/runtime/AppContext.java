package ddb.runtime;

import android.app.Activity;
import android.app.Application;
import android.content.ContentProvider;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.util.ArrayList;
import java.util.List;

/** What the app's Application, Activity and providers are all given. */
final class AppContext extends Context {
    private final Manifest manifest;
    private final ClassLoader loader;
    private final AssetManager assets;
    private final AppStorage storage;
    final AppPackageManager packages;
    final List<ContentProvider> providers = new ArrayList<>();
    Application application;
    Activity activity;

    AppContext(Manifest manifest, ClassLoader loader, AssetManager assets, AppStorage storage) {
        this.manifest = manifest;
        this.loader = loader;
        this.assets = assets;
        this.storage = storage;
        packages = new AppPackageManager(manifest);
    }

    @Override public Context getApplicationContext() {
        if (application == null) throw new IllegalStateException("there is no Application yet");
        return application;
    }
    @Override public String getPackageName() { return manifest.packageName; }
    @Override public ApplicationInfo getApplicationInfo() { return packages.applicationInfo(true); }
    @Override public ClassLoader getClassLoader() { return loader; }
    @Override public PackageManager getPackageManager() { return packages; }
    @Override public Resources getResources() { return manifest.resources; }
    @Override public AssetManager getAssets() { return assets; }

    @Override public File getFilesDir() { return storage.getFilesDir(); }
    @Override public File getCacheDir() { return storage.getCacheDir(); }
    @Override public FileInputStream openFileInput(String name) throws FileNotFoundException { return storage.openFileInput(name); }
    @Override public FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException { return storage.openFileOutput(name, mode); }
    @Override public SharedPreferences getSharedPreferences(String name, int mode) { return storage.getSharedPreferences(name, mode); }
}
