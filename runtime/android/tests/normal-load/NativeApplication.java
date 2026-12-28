package dev.ddb.external;
import android.app.Application;

public final class NativeApplication extends Application {
    static boolean ready;
    static boolean skip;
    @Override public void onCreate() {
        super.onCreate();
        String mode = getApplicationInfo().metaData.getString("load-mode");
        if ("skip".equals(mode)) { skip = true; return; }
        // Ordinary Android app API, not a DDB-specific application call.
        System.loadLibrary(mode);
        ready = true;
    }
}
