package android.app;

import android.content.Context;
import android.content.ContextWrapper;
import android.content.Intent;
import android.os.IBinder;

/** A bound, app-owned, same-process component, not a remote Binder endpoint. */
public abstract class Service extends ContextWrapper {
    private Application application;
    public Service() { super(null); }
    public final Application getApplication() { return application; }
    public final void ddbAttach(Context context, Application owner) {
        if (application != null || owner == null) throw new IllegalStateException("Service not attachable");
        attachBaseContext(context);
        if (getBaseContext() != context) throw new IllegalStateException("Service did not attach its context");
        application = owner;
    }
    public void onCreate() { }
    public abstract IBinder onBind(Intent intent);
    public boolean onUnbind(Intent intent) { return false; }
    public void onDestroy() { }
}
