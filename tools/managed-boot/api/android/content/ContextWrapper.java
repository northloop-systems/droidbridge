package android.content;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import android.os.Handler;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;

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

    @Override public File getFilesDir() {
        return attached().getFilesDir();
    }
    @Override public File getCacheDir() {
        return attached().getCacheDir();
    }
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
    @Override public boolean ddbBindService(Context caller, Intent service, ServiceConnection connection, int flags) {
        return attached().ddbBindService(caller, service, connection, flags);
    }
    @Override public void ddbUnbindService(Context caller, ServiceConnection connection) {
        attached().ddbUnbindService(caller, connection);
    }
    @Override public void ddbDispatchLocalServices(Context caller) { attached().ddbDispatchLocalServices(caller); }
    @Override public Intent ddbRegisterReceiver(Context caller, BroadcastReceiver receiver, IntentFilter filter, String permission, Handler scheduler, int flags) {
        return attached().ddbRegisterReceiver(caller, receiver, filter, permission, scheduler, flags);
    }
    @Override public void ddbUnregisterReceiver(Context caller, BroadcastReceiver receiver) { attached().ddbUnregisterReceiver(caller,receiver); }
    @Override public void ddbSendBroadcast(Context caller, Intent intent, String permission) { attached().ddbSendBroadcast(caller,intent,permission); }
    @Override public void ddbDispatchLocalBroadcasts(Context caller) { attached().ddbDispatchLocalBroadcasts(caller); }
    @Override public Object getSystemService(String name) { return attached().getSystemService(name); }
}
