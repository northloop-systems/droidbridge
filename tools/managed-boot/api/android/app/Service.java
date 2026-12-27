package android.app;

import android.content.ContextWrapper;
import android.content.Intent;
import android.os.IBinder;

/** Local component construction only. No service manager or remote IPC. */
public abstract class Service extends ContextWrapper {
    public Service() { super(null); }
    public void onCreate() { }
    public void onDestroy() { }
    public abstract IBinder onBind(Intent intent);
}
