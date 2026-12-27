package android.app;

import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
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
import java.util.ArrayList;
import java.util.Objects;
import java.util.function.Consumer;

public class Activity extends ContextThemeWrapper {
    private Window window;
    private Application application;
    private Intent intent;
    private FragmentManager fragments;
    private volatile int requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;

    public int getRequestedOrientation() { return requestedOrientation; }
    public void setRequestedOrientation(int orientation) {
        requireMainThread();
        if (application == null) throw new IllegalStateException("Activity not attached");
        checkOrientation(orientation);
        // The logical request is retained; the fixed software display does not rotate or recreate.
        requestedOrientation = orientation;
    }
    private static void checkOrientation(int orientation) {
        if (orientation < ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED || orientation > ActivityInfo.SCREEN_ORIENTATION_LOCKED)
            throw new IllegalArgumentException("unsupported requested orientation");
    }
    // Per-instance registrations are available even before Activity attachment.
    private final ArrayList<Application.ActivityLifecycleCallbacks> lifecycleCallbacks = new ArrayList<>();

    public void registerActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) {
        synchronized (lifecycleCallbacks) { lifecycleCallbacks.add(Objects.requireNonNull(callback, "callback")); }
    }
    public void unregisterActivityLifecycleCallbacks(Application.ActivityLifecycleCallbacks callback) {
        synchronized (lifecycleCallbacks) { lifecycleCallbacks.remove(Objects.requireNonNull(callback, "callback")); }
    }

    private enum LifecycleOrder {
        ENTER_BEFORE(true, false), ENTER_AFTER(false, false),
        EXIT_BEFORE(true, true), EXIT_AFTER(false, true);
        final boolean applicationFirst;
        final boolean reverse;
        LifecycleOrder(boolean applicationFirst, boolean reverse) {
            this.applicationFirst = applicationFirst;
            this.reverse = reverse;
        }
    }

    public FragmentManager getFragmentManager() {
        requireMainThread();
        if (fragments == null) throw new IllegalStateException("Activity not attached");
        return fragments;
    }

    public final Application getApplication() { return application; }
    public Intent getIntent() { return intent; }
    public void setIntent(Intent value) { intent = value; }

    public final void ddbAttach(Context context, Application owner, Intent initialIntent, int orientation) {
        requireMainThread();
        if (owner == null || initialIntent == null || application != null) throw new IllegalStateException("activity not attachable");
        checkOrientation(orientation);
        requestedOrientation = orientation;
        application = owner;
        intent = initialIntent;
        attachBaseContext(context);
        window = new Window(this);
        fragments = new FragmentManager(this);
        if (getBaseContext() != context) throw new IllegalStateException("activity did not attach its context");
    }

    protected void onCreate(Bundle state) { lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityCreated(this, state)); }
    protected void onStart() { lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityStarted(this)); }
    protected void onResume() { lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityResumed(this)); }
    protected void onPause() { lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityPaused(this)); }
    protected void onStop() { lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityStopped(this)); }
    protected void onDestroy() { lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityDestroyed(this)); }
    protected void onPostResume() { }
    // The bounded cold-launch driver does not save/recreate instance state.
    protected void onSaveInstanceState(Bundle state) {
        if (state == null) throw new NullPointerException("state");
        lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivitySaveInstanceState(this, state));
    }
    public void onConfigurationChanged(Configuration configuration) { }
    public boolean onTouchEvent(MotionEvent event) { return false; }

    private boolean running;
    private boolean launchAttempted;

    public final boolean dispatchTouchEvent(MotionEvent event) {
        if (event == null || !running || !window.ddbAcceptsTouch()) return false;
        return onTouchEvent(event);
    }

    public Window getWindow() { return window; }
    public final boolean requestWindowFeature(int feature) { return window.requestFeature(feature); }
    public void onWindowAttributesChanged(WindowManager.LayoutParams params) { }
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

    private String drive(boolean interactive) {
        launch();
        try {
            getBaseContext().ddbDispatchLocalServices(this);
            getBaseContext().ddbDispatchLocalBroadcasts(this);
            window.ddbShow();
            if (interactive) { interact(); getBaseContext().ddbDispatchLocalServices(this); getBaseContext().ddbDispatchLocalBroadcasts(this); }
            return finishCanvas();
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
        lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityPreCreated(this, null));
        fragments.advance(1);
        onCreate(null);
        fragments.advance(2);
        lifecycle(LifecycleOrder.ENTER_AFTER, callback -> callback.onActivityPostCreated(this, null));
        lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityPreStarted(this));
        onStart();
        fragments.advance(3);
        lifecycle(LifecycleOrder.ENTER_AFTER, callback -> callback.onActivityPostStarted(this));
        running = true;
        performResume();
    }

    private void lifecycle(LifecycleOrder order, Consumer<Application.ActivityLifecycleCallbacks> event) {
        requireMainThread();
        if (application == null) throw new IllegalStateException("activity not attached");
        // Snapshot each scope immediately before dispatching it. An application callback
        // can register an Activity callback in the same application-first event (and vice versa).
        if (order.applicationFirst) application.dispatchLifecycle(event);
        Application.ActivityLifecycleCallbacks[] snapshot;
        synchronized (lifecycleCallbacks) {
            snapshot = lifecycleCallbacks.toArray(new Application.ActivityLifecycleCallbacks[0]);
        }
        for (int i = 0; i < snapshot.length; i++) {
            event.accept(snapshot[order.reverse ? snapshot.length - i - 1 : i]);
        }
        if (!order.applicationFirst) application.dispatchLifecycle(event);
    }

    private void performResume() {
        lifecycle(LifecycleOrder.ENTER_BEFORE, callback -> callback.onActivityPreResumed(this));
        onResume();
        fragments.advance(4);
        onPostResume();
        lifecycle(LifecycleOrder.ENTER_AFTER, callback -> callback.onActivityPostResumed(this));
    }
    private void performPause() {
        lifecycle(LifecycleOrder.EXIT_BEFORE, callback -> callback.onActivityPrePaused(this));
        fragments.advance(3);
        onPause();
        lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityPostPaused(this));
    }
    private void performStop() {
        lifecycle(LifecycleOrder.EXIT_BEFORE, callback -> callback.onActivityPreStopped(this));
        fragments.advance(2);
        onStop();
        lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityPostStopped(this));
    }
    private void performDestroy() {
        lifecycle(LifecycleOrder.EXIT_BEFORE, callback -> callback.onActivityPreDestroyed(this));
        fragments.advance(0);
        onDestroy();
        lifecycle(LifecycleOrder.EXIT_AFTER, callback -> callback.onActivityPostDestroyed(this));
    }

    private String finishCanvas() {
        ViewGroup content = (ViewGroup) window.getDecorView();
        if (content.getChildCount() == 0) throw new IllegalStateException("fixture Activity did not set a view");
        Canvas frame = new Canvas();
        content.draw(frame);
        return frame.ddbFinish();
    }
}
