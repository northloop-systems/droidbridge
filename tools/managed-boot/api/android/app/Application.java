package android.app;

import android.content.Context;
import android.content.ContextWrapper;

public class Application extends ContextWrapper {
    public Application() { super(null); }
    public void onCreate() { }

    /** Internal process entry; attachment invokes the application's override. */
    public final void ddbAttach(Context context) {
        attachBaseContext(context);
        if (getBaseContext() != context) throw new IllegalStateException("application did not attach its context");
    }
}
