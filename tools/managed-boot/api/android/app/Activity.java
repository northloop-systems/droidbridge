package android.app;

import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Looper;
import android.view.ContextThemeWrapper;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.view.MotionEvent;

public class Activity extends ContextThemeWrapper {
    private Window window;
    private Application application;
    private Intent intent;
    private FragmentManager fragments;

    public FragmentManager getFragmentManager() {
        requireMainThread();
        if (fragments == null) throw new IllegalStateException("Activity not attached");
        return fragments;
    }

    public final Application getApplication() { return application; }
    public int getRequestedOrientation() { return 11; }
    public final boolean requestWindowFeature(int feature) { return feature == 1; }
    private final java.util.concurrent.CopyOnWriteArrayList<Application.ActivityLifecycleCallbacks> listeners = new java.util.concurrent.CopyOnWriteArrayList<>();
    public void registerActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks cb) { listeners.add(cb); }
    public void unregisterActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks cb) { listeners.remove(cb); }
    private final android.window.OnBackInvokedDispatcher back = new android.window.OnBackInvokedDispatcher() {
        private final java.util.Map<android.window.OnBackInvokedCallback, Integer> callbacks = new java.util.LinkedHashMap<>();
        public void registerOnBackInvokedCallback(int priority, android.window.OnBackInvokedCallback cb) { callbacks.put(cb, priority); }
        public void unregisterOnBackInvokedCallback(android.window.OnBackInvokedCallback cb) { callbacks.remove(cb); }
    };
    public android.window.OnBackInvokedDispatcher getOnBackInvokedDispatcher() { return back; }
    public boolean isInMultiWindowMode() { return false; }
    public boolean isInPictureInPictureMode() { return false; }
    public Intent getIntent() { return intent; }
    public void setIntent(Intent value) { intent = value; }

    public final void ddbAttach(Context context, Application owner, Intent initialIntent) {
        requireMainThread();
        if (owner == null || initialIntent == null || application != null) throw new IllegalStateException("activity not attachable");
        application = owner;
        intent = initialIntent;
        attachBaseContext(context);
        window = new Window(this);
        fragments = new FragmentManager(this);
        if (getBaseContext() != context) throw new IllegalStateException("activity did not attach its context");
    }

    protected void onCreate(Bundle state) { lifecycle(callback -> callback.onActivityCreated(this, state)); }
    protected void onStart() { lifecycle(callback -> callback.onActivityStarted(this)); }
    protected void onResume() { lifecycle(callback -> callback.onActivityResumed(this)); }
    protected void onPause() { lifecycle(callback -> callback.onActivityPaused(this)); }
    protected void onStop() { lifecycle(callback -> callback.onActivityStopped(this)); }
    protected void onDestroy() { lifecycle(callback -> callback.onActivityDestroyed(this)); }
    protected void onPostResume() { }
    // The bounded cold-launch driver does not save/recreate instance state.
    protected void onSaveInstanceState(Bundle state) {
        if (state == null) throw new NullPointerException("state");
        lifecycle(callback -> callback.onActivitySaveInstanceState(this, state));
    }
    public void onConfigurationChanged(Configuration configuration) { }
    public boolean onTouchEvent(MotionEvent event) { return false; }

    private boolean running;
    private boolean launchAttempted;

    public final boolean dispatchTouchEvent(MotionEvent event) {
        if (event == null || !running) return false;
        return onTouchEvent(event);
    }

    public Window getWindow() { return window; }
    public WindowManager getWindowManager() { return window.getWindowManager(); }
    @Override public Object getSystemService(String name) {
        return WINDOW_SERVICE.equals(name) ? getWindowManager() : super.getSystemService(name);
    }
    public void setContentView(View view) { window.setContentView(view); }
    public void addContentView(View view, ViewGroup.LayoutParams params) { window.addContentView(view, params); }

    public final String ddbBootOnce() {
        requireMainThread();
        return drive(false);
    }

    public final String ddbDriveInteraction() {
        requireMainThread();
        return drive(true);
    }

    public void onWindowFocusChanged(boolean focused) {}
    public boolean isFinishing() { return !running; }
    private boolean fullyDrawnReported;
    public void reportFullyDrawn() {
        if (fullyDrawnReported) return;
        fullyDrawnReported = true;
        System.err.println("Probe: Activity.reportFullyDrawn requested");
    }
    private String drive(boolean interactive) {
        launch();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            System.err.println("Diagnostic thread " + thread.getName());
            error.printStackTrace(System.err);
        });
        try {
            window.ddbShow();
            System.err.println("Probe: window shown");
            onWindowFocusChanged(true);
            android.os.Handler.probeSurface();
            if (interactive) interact();
            return finishCanvas();
        } catch (RuntimeException | Error failure) {
            failure.printStackTrace(System.err);
            throw failure;
        } finally {
            running = false;
            try {
                performPause();
                performStop();
            } catch (RuntimeException | Error failure) {
                failure.printStackTrace(System.err);
                throw failure;
            } finally {
                window.ddbHide();
            }
            performDestroy();
        }
    }

    private void interact() {
        if (!dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 8, 12))
            || !dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_MOVE, 24, 9))
            || !dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_UP, 24, 9))) {
            throw new IllegalStateException("fixture touch did not reach the Activity");
        }
        running = false;
        performPause();
        if (dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 2, 2))) {
            throw new IllegalStateException("paused touch escaped Activity gate");
        }
        System.err.println("DDB Activity refused input while paused");
        running = true;
        performResume();
        window.ddbResize(40, 30);
        onConfigurationChanged(getResources().getConfiguration());
    }

    private static void requireMainThread() {
        Looper main = Looper.getMainLooper();
        if (main == null || Looper.myLooper() != main) throw new IllegalStateException("Activity requires main Looper");
    }

    private void launch() {
        if (application == null || launchAttempted) throw new IllegalStateException("Activity is not available to launch");
        launchAttempted = true;
        lifecycle(callback -> callback.onActivityPreCreated(this, null));
        fragments.advance(1);
        onCreate(null);
        System.err.println("Probe: Activity onCreate returned");
        fragments.advance(2);
        lifecycle(callback -> callback.onActivityPostCreated(this, null));
        lifecycle(callback -> callback.onActivityPreStarted(this));
        onStart();
        System.err.println("Probe: Activity onStart returned");
        fragments.advance(3);
        lifecycle(callback -> callback.onActivityPostStarted(this));
        running = true;
        performResume();
    }

    private void lifecycle(java.util.function.Consumer<Application.ActivityLifecycleCallbacks> event) {
        requireMainThread();
        if (application == null) throw new IllegalStateException("activity not attached");
        java.util.Iterator<Application.ActivityLifecycleCallbacks> current = listeners.iterator();
        application.dispatchLifecycle(event);
        current.forEachRemaining(event);
    }

    private void performResume() {
        lifecycle(callback -> callback.onActivityPreResumed(this));
        onResume();
        System.err.println("Probe: Activity onResume returned");
        fragments.advance(4);
        onPostResume();
        lifecycle(callback -> callback.onActivityPostResumed(this));
    }
    private void performPause() {
        lifecycle(callback -> callback.onActivityPrePaused(this));
        fragments.advance(3);
        onPause();
        lifecycle(callback -> callback.onActivityPostPaused(this));
    }
    private void performStop() {
        lifecycle(callback -> callback.onActivityPreStopped(this));
        fragments.advance(2);
        onStop();
        lifecycle(callback -> callback.onActivityPostStopped(this));
    }
    private void performDestroy() {
        lifecycle(callback -> callback.onActivityPreDestroyed(this));
        fragments.advance(0);
        onDestroy();
        lifecycle(callback -> callback.onActivityPostDestroyed(this));
    }

    private String finishCanvas() {
        ViewGroup content = (ViewGroup) window.getDecorView();
        if (content.getChildCount() == 0) throw new IllegalStateException("fixture Activity did not set a view");
        Canvas frame = new Canvas();
        content.draw(frame);
        return frame.ddbFinish();
    }
}
