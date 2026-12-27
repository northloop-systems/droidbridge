package android.app;

import android.content.Context;
import android.content.ContextWrapper;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.Objects;
import java.util.function.Consumer;

public class Application extends ContextWrapper {
    public interface ActivityLifecycleCallbacks {
        default void onActivityPreCreated(Activity activity, Bundle state) { }
        void onActivityCreated(Activity activity, Bundle state);
        default void onActivityPostCreated(Activity activity, Bundle state) { }
        default void onActivityPreStarted(Activity activity) { }
        void onActivityStarted(Activity activity);
        default void onActivityPostStarted(Activity activity) { }
        default void onActivityPreResumed(Activity activity) { }
        void onActivityResumed(Activity activity);
        default void onActivityPostResumed(Activity activity) { }
        default void onActivityPrePaused(Activity activity) { }
        void onActivityPaused(Activity activity);
        default void onActivityPostPaused(Activity activity) { }
        default void onActivityPreStopped(Activity activity) { }
        void onActivityStopped(Activity activity);
        default void onActivityPostStopped(Activity activity) { }
        default void onActivityPreSaveInstanceState(Activity activity, Bundle state) { }
        void onActivitySaveInstanceState(Activity activity, Bundle state);
        default void onActivityPostSaveInstanceState(Activity activity, Bundle state) { }
        default void onActivityPreDestroyed(Activity activity) { }
        void onActivityDestroyed(Activity activity);
        default void onActivityPostDestroyed(Activity activity) { }
    }

    private final ArrayList<ActivityLifecycleCallbacks> callbacks = new ArrayList<>();

    public void registerActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        synchronized (callbacks) { callbacks.add(Objects.requireNonNull(callback, "callback")); }
    }
    public void unregisterActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        synchronized (callbacks) { callbacks.remove(Objects.requireNonNull(callback, "callback")); }
    }

    // Snapshot the list before app code runs: duplicate entries remain ordered,
    // and registration changes take effect in the next dispatch.
    final void dispatchLifecycle(Consumer<ActivityLifecycleCallbacks> event) {
        ActivityLifecycleCallbacks[] snapshot;
        synchronized (callbacks) { snapshot = callbacks.toArray(new ActivityLifecycleCallbacks[0]); }
        for (ActivityLifecycleCallbacks callback : snapshot) event.accept(callback);
    }

    public Application() { super(null); }
    public void onCreate() { }

    /** Internal process entry; attachment invokes the application's override. */
    public final void ddbAttach(Context context) {
        attachBaseContext(context);
        if (getBaseContext() != context) throw new IllegalStateException("application did not attach its context");
    }
}
