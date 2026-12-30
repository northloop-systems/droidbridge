package android.app;

import android.content.ComponentCallbacks2;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Looper;
import android.util.AttributeSet;
import android.view.ContextThemeWrapper;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import android.os.Handler;
import ddb.runtime.MainThread;
import ddb.runtime.Screens;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

/** The app's only screen. It is created once, stays in front, and ends with the app. */
public class Activity extends ContextThemeWrapper implements Window.Callback, KeyEvent.Callback, ComponentCallbacks2, LayoutInflater.Factory2 {
    public static final int RESULT_CANCELED = 0;
    public static final int RESULT_OK = -1;
    private static final int SCREEN_ORIENTATION_UNSPECIFIED = -1;
    private static final int TASK = 1;

    /** How far its life is. */
    public static final int DDB_NONE = 0;
    public static final int DDB_CREATED = 1;
    public static final int DDB_STARTED = 2;
    public static final int DDB_SHOWN = 3;

    private final List<Application.ActivityLifecycleCallbacks> listeners = new CopyOnWriteArrayList<>();
    private final OnBackInvokedDispatcher back = new BackCallbacks();
    private Application application;
    private Intent intent;
    private Window window;
    private FragmentManager fragments;
    private int requestedOrientation = SCREEN_ORIENTATION_UNSPECIFIED;
    private int state = DDB_NONE;
    private boolean finishing;
    private boolean wasStopped;
    private Activity caller;
    private int request = -1;
    private int result = RESULT_CANCELED;
    private Intent resultData;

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
    public final boolean requestWindowFeature(int feature) { return window.requestFeature(feature); }
    public void setContentView(View view) { window.setContentView(view); }
    public void setContentView(View view, ViewGroup.LayoutParams params) { window.setContentView(view, params); }
    public <T extends View> T findViewById(int id) { return window.findViewById(id); }
    public View getCurrentFocus() { return window.getCurrentFocus(); }
    public LayoutInflater getLayoutInflater() { return window.getLayoutInflater(); }
    public void setTitle(CharSequence value) { window.setTitle(value); }
    public final CharSequence getTitle() { return window.ddbTitle(); }

    public ComponentName getComponentName() { return intent.getComponent(); }
    public String getLocalClassName() { return getComponentName().getClassName(); }
    public int getTaskId() { return TASK; }
    public boolean isTaskRoot() { return caller == null; }
    public ComponentName getCallingActivity() { return caller == null || request < 0 ? null : caller.getComponentName(); }
    public String getCallingPackage() { return getCallingActivity() == null ? null : getPackageName(); }
    public final Activity getParent() { return null; }
    public final boolean isChild() { return false; }
    public boolean isChangingConfigurations() { return false; }
    public int getChangingConfigurations() { return 0; }
    public void addContentView(View view, ViewGroup.LayoutParams params) { window.addContentView(view, params); }

    /** The window stays as it is, whatever the app wants. */
    public void setRequestedOrientation(int value) { requestedOrientation = value; }
    public int getRequestedOrientation() { return requestedOrientation; }
    public boolean isInMultiWindowMode() { return false; }
    public boolean isInPictureInPictureMode() { return false; }
    public boolean isFinishing() { return finishing; }
    public boolean isDestroyed() { return finishing && state == DDB_NONE; }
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
    @Override public void onConfigurationChanged(Configuration configuration) { }
    @Override public void onLowMemory() { }
    @Override public void onTrimMemory(int level) { }
    @Override public View onCreateView(String name, Context context, AttributeSet attributes) { return null; }
    @Override public View onCreateView(View parent, String name, Context context, AttributeSet attributes) { return onCreateView(name, context, attributes); }
    public void onWindowFocusChanged(boolean focused) { }
    public boolean onTouchEvent(MotionEvent event) { return false; }
    public void onContentChanged() { }
    public void onAttachedToWindow() { }
    public void onDetachedFromWindow() { }
    public void onWindowAttributesChanged(WindowManager.LayoutParams attributes) { }
    protected void onPostCreate(Bundle state) { }
    protected void onRestart() { }
    protected void onUserLeaveHint() { }
    public void onUserInteraction() { }

    public final void ddbAttach(Context context, Application owner, Intent initial) {
        requireMainThread();
        if (owner == null || initial == null || application != null) throw new IllegalStateException("Activity cannot be attached");
        application = owner;
        intent = initial;
        attachBaseContext(context);
        window = new Window(this);
        window.setCallback(this);
        fragments = new FragmentManager(this);
        if (getBaseContext() != context) throw new IllegalStateException("Activity did not attach its context");
    }

    /** Now, if this is the main thread. */
    public final void runOnUiThread(Runnable work) {
        if (Looper.getMainLooper().isCurrentThread()) work.run();
        else new Handler(Looper.getMainLooper()).post(work);
    }

    /** The Activity's whole life, on the main thread, and that of the others that it starts. */
    public final void ddbRun() {
        requireMainThread();
        if (application == null || state != DDB_NONE || finishing) throw new IllegalStateException("Activity cannot be launched");
        if (MainThread.hasLoop()) {
            Screens.run(this);
            return;
        }
        try {
            ddbTo(DDB_SHOWN);
            MainThread.lend();
        } finally {
            finishing = true;
            ddbTo(DDB_NONE);
        }
    }

    /** Moves the Activity's life to this point, one step after the other. */
    public final void ddbTo(int wanted) {
        requireMainThread();
        while (state < wanted && !finishing) {
            state++;
            switch (state) {
                case DDB_CREATED: performCreate(); break;
                case DDB_STARTED: performStart(); break;
                default: show();
            }
        }
        // One that ends while it starts is not asked again before it is taken away.
        while (state > wanted) {
            state--;
            switch (state) {
                case DDB_STARTED: hide(); break;
                case DDB_CREATED: performStop(); break;
                default: performDestroy();
            }
        }
    }
    private void show() {
        performResume();
        // The app's own handler expects one of Android's behind it, and tells nobody else.
        Thread.setDefaultUncaughtExceptionHandler(null);
        window.ddbShow();
        onAttachedToWindow();
        window.ddbFocus(true);
        onWindowFocusChanged(true);
    }
    private void hide() {
        try {
            if (window.isActive() && MainThread.hasLoop()) {
                window.ddbFocus(false);
                onWindowFocusChanged(false);
            }
            performPause();
        } finally {
            window.ddbHide();
        }
        onDetachedFromWindow();
    }

    public void startActivity(Intent wanted, Bundle options) { startActivityForResult(wanted, -1, options); }
    @Override public void startActivity(Intent wanted) { startActivity(wanted, null); }
    public void startActivityForResult(Intent wanted, int code) { startActivityForResult(wanted, code, null); }
    public void startActivityForResult(Intent wanted, int code, Bundle options) { Screens.open(wanted, this, code); }
    protected void onActivityResult(int code, int outcome, Intent data) { }
    public final void setResult(int outcome) { setResult(outcome, null); }
    public final void setResult(int outcome, Intent data) {
        result = outcome;
        resultData = data;
    }
    public final void ddbSetCaller(Activity activity, int code) {
        caller = activity;
        request = code;
    }
    public final void ddbTellCaller() {
        if (caller != null && request >= 0 && !caller.finishing) caller.onActivityResult(request, result, resultData);
    }
    protected void onNewIntent(Intent value) { }
    public final void ddbNewIntent(Intent value) { onNewIntent(value); }

    public void finish() {
        if (finishing) return;
        finishing = true;
        Screens.close(this);
    }
    public void finishAndRemoveTask() { finish(); }
    public void finishAffinity() { finish(); }
    /** Out of sight is not possible for a window. */
    public boolean moveTaskToBack(boolean always) { return false; }
    /** The first screen stays, as in newer Androids. The user closes the window instead. */
    public void onBackPressed() { if (!isTaskRoot()) finish(); }

    // Keys and touches go to the views first.
    public boolean dispatchTouchEvent(MotionEvent event) {
        return event != null && isRunning() && (window.getDecorView().dispatchTouchEvent(event) || onTouchEvent(event));
    }
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return event != null && isRunning() && (window.getDecorView().dispatchGenericMotionEvent(event) || onGenericMotionEvent(event));
    }
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event == null || !isRunning()) return false;
        if (window.getDecorView().dispatchKeyEvent(event)) return true;
        return event.dispatch(this);
    }
    public boolean onGenericMotionEvent(MotionEvent event) { return false; }
    @Override public boolean onKeyDown(int code, KeyEvent event) {
        if (code != KeyEvent.KEYCODE_BACK) return false;
        event.startTracking();
        return true;
    }
    @Override public boolean onKeyUp(int code, KeyEvent event) {
        if (code != KeyEvent.KEYCODE_BACK || event.isCanceled()) return false;
        onBackPressed();
        return true;
    }
    private boolean isRunning() { return state == DDB_SHOWN; }

    private void performCreate() {
        lifecycle(callback -> callback.onActivityPreCreated(this, null));
        fragments.advance(FragmentManager.CREATED);
        onCreate(null);
        if (!finishing) onPostCreate(null);
        fragments.advance(FragmentManager.ACTIVITY_CREATED);
        lifecycle(callback -> callback.onActivityPostCreated(this, null));
    }
    private void performStart() {
        if (wasStopped) onRestart();
        wasStopped = false;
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
        wasStopped = true;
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
