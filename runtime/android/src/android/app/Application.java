package android.app;

import android.content.Context;
import android.content.ContextWrapper;
import android.os.Bundle;
import android.os.Process;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

/** The app as a whole. */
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

    private final List<ActivityLifecycleCallbacks> callbacks = new CopyOnWriteArrayList<>();

    public Application() { super(null); }
    public void onCreate() { }

    /** There is only one process, which has the name of the app. */
    public static String getProcessName() { return Process.myProcessName(); }

    public void registerActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        callbacks.add(Objects.requireNonNull(callback, "callback"));
    }
    public void unregisterActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        callbacks.remove(Objects.requireNonNull(callback, "callback"));
    }
    /** Callbacks that are added meanwhile only hear of the next event. */
    final void dispatchLifecycle(Consumer<ActivityLifecycleCallbacks> event) { callbacks.forEach(event); }

    public final void ddbAttach(Context context) {
        attachBaseContext(context);
        if (getBaseContext() != context) throw new IllegalStateException("Application did not attach its context");
    }
}
