package android.app;

import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Looper;
import android.view.ContextThemeWrapper;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import ddb.runtime.MainThread;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

/** The app's only screen. It is created once, stays in front, and ends with the app. */
public class Activity extends ContextThemeWrapper {
    private static final int SCREEN_ORIENTATION_USER_LANDSCAPE = 11;

    private final List<Application.ActivityLifecycleCallbacks> listeners = new CopyOnWriteArrayList<>();
    private final OnBackInvokedDispatcher back = new BackCallbacks();
    private Application application;
    private Intent intent;
    private Window window;
    private FragmentManager fragments;
    private boolean launched;
    private boolean running;

    /** Kept for the app. DroidBridge never goes back. */
    private static final class BackCallbacks implements OnBackInvokedDispatcher {
        private final Map<OnBackInvokedCallback, Integer> callbacks = new ConcurrentHashMap<>();
        @Override public void registerOnBackInvokedCallback(int priority, OnBackInvokedCallback callback) { callbacks.put(callback, priority); }
        @Override public void unregisterOnBackInvokedCallback(OnBackInvokedCallback callback) { callbacks.remove(callback); }
    }

    public final Application getApplication() { return application; }
    public Intent getIntent() { return intent; }
    public void setIntent(Intent value) { intent = value; }
    public FragmentManager getFragmentManager() {
        requireMainThread();
        if (fragments == null) throw new IllegalStateException("Activity not attached");
        return fragments;
    }
    public OnBackInvokedDispatcher getOnBackInvokedDispatcher() { return back; }
    public void registerActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) { listeners.add(callback); }
    public void unregisterActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) { listeners.remove(callback); }

    public Window getWindow() { return window; }
    public WindowManager getWindowManager() { return window.getWindowManager(); }
    @Override public Object getSystemService(String name) {
        return WINDOW_SERVICE.equals(name) ? getWindowManager() : super.getSystemService(name);
    }
    public final boolean requestWindowFeature(int feature) { return feature == Window.FEATURE_NO_TITLE; }
    public void setContentView(View view) { window.setContentView(view); }
    public void addContentView(View view, ViewGroup.LayoutParams params) { window.addContentView(view, params); }

    public int getRequestedOrientation() { return SCREEN_ORIENTATION_USER_LANDSCAPE; }
    public boolean isInMultiWindowMode() { return false; }
    public boolean isInPictureInPictureMode() { return false; }
    public boolean isFinishing() { return !running; }
    public void reportFullyDrawn() { }

    protected void onCreate(Bundle state) { lifecycle(callback -> callback.onActivityCreated(this, state)); }
    protected void onStart() { lifecycle(callback -> callback.onActivityStarted(this)); }
    protected void onResume() { lifecycle(callback -> callback.onActivityResumed(this)); }
    protected void onPostResume() { }
    protected void onPause() { lifecycle(callback -> callback.onActivityPaused(this)); }
    protected void onStop() { lifecycle(callback -> callback.onActivityStopped(this)); }
    protected void onDestroy() { lifecycle(callback -> callback.onActivityDestroyed(this)); }
    /** Never called by DroidBridge, which does not start an Activity a second time. */
    protected void onSaveInstanceState(Bundle state) {
        if (state == null) throw new NullPointerException("state");
        lifecycle(callback -> callback.onActivitySaveInstanceState(this, state));
    }
    public void onConfigurationChanged(Configuration configuration) { }
    public void onWindowFocusChanged(boolean focused) { }
    public boolean onTouchEvent(MotionEvent event) { return false; }
    public final boolean dispatchTouchEvent(MotionEvent event) {
        return event != null && running && onTouchEvent(event);
    }

    public final void ddbAttach(Context context, Application owner, Intent initial) {
        requireMainThread();
        if (owner == null || initial == null || application != null) throw new IllegalStateException("Activity cannot be attached");
        application = owner;
        intent = initial;
        attachBaseContext(context);
        window = new Window(this);
        fragments = new FragmentManager(this);
        if (getBaseContext() != context) throw new IllegalStateException("Activity did not attach its context");
    }

    /** The Activity's whole life, on the main thread. */
    public final void ddbRun() {
        requireMainThread();
        if (application == null || launched) throw new IllegalStateException("Activity cannot be launched");
        launched = true;
        performCreate();
        performStart();
        running = true;
        performResume();
        // The app's own handler expects one of Android's behind it, and tells nobody else.
        Thread.setDefaultUncaughtExceptionHandler(null);
        try {
            window.ddbShow();
            onWindowFocusChanged(true);
            MainThread.lend();
        } finally {
            running = false;
            try {
                performPause();
                performStop();
            } finally {
                window.ddbHide();
            }
            performDestroy();
        }
    }

    private void performCreate() {
        lifecycle(callback -> callback.onActivityPreCreated(this, null));
        fragments.advance(FragmentManager.CREATED);
        onCreate(null);
        fragments.advance(FragmentManager.ACTIVITY_CREATED);
        lifecycle(callback -> callback.onActivityPostCreated(this, null));
    }
    private void performStart() {
        lifecycle(callback -> callback.onActivityPreStarted(this));
        onStart();
        fragments.advance(FragmentManager.STARTED);
        lifecycle(callback -> callback.onActivityPostStarted(this));
    }
    private void performResume() {
        lifecycle(callback -> callback.onActivityPreResumed(this));
        onResume();
        fragments.advance(FragmentManager.RESUMED);
        onPostResume();
        lifecycle(callback -> callback.onActivityPostResumed(this));
    }
    private void performPause() {
        lifecycle(callback -> callback.onActivityPrePaused(this));
        fragments.advance(FragmentManager.STARTED);
        onPause();
        lifecycle(callback -> callback.onActivityPostPaused(this));
    }
    private void performStop() {
        lifecycle(callback -> callback.onActivityPreStopped(this));
        fragments.advance(FragmentManager.ACTIVITY_CREATED);
        onStop();
        lifecycle(callback -> callback.onActivityPostStopped(this));
    }
    private void performDestroy() {
        lifecycle(callback -> callback.onActivityPreDestroyed(this));
        fragments.advance(FragmentManager.NONE);
        onDestroy();
        lifecycle(callback -> callback.onActivityPostDestroyed(this));
    }

    /** Listeners that are added meanwhile only hear of the next event. */
    private void lifecycle(Consumer<Application.ActivityLifecycleCallbacks> event) {
        requireMainThread();
        if (application == null) throw new IllegalStateException("Activity not attached");
        Iterator<Application.ActivityLifecycleCallbacks> current = listeners.iterator();
        application.dispatchLifecycle(event);
        current.forEachRemaining(event);
    }

    private static void requireMainThread() {
        Looper main = Looper.getMainLooper();
        if (main == null || Looper.myLooper() != main) throw new IllegalStateException("Activity requires the main thread");
    }
}
