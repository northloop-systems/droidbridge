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

    public final Application getApplication() { return application; }
    public Intent getIntent() { return intent; }
    public void setIntent(Intent value) { intent = value; }

    public final void ddbAttach(Context context, Application owner, Intent initialIntent) {
        requireMainThread();
        if (owner == null || initialIntent == null || application != null) throw new IllegalStateException("activity not attachable");
        application = owner;
        intent = initialIntent;
        attachBaseContext(context);
        window = new Window(this);
        if (getBaseContext() != context) throw new IllegalStateException("activity did not attach its context");
    }

    protected void onCreate(Bundle state) { }
    protected void onStart() { }
    protected void onResume() { }
    protected void onPause() { }
    protected void onStop() { }
    protected void onDestroy() { }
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

    private String drive(boolean interactive) {
        launch();
        try {
            window.ddbShow();
            if (interactive) interact();
            return finishCanvas();
        } finally {
            running = false;
            try {
                onPause();
                onStop();
            } finally {
                window.ddbHide();
            }
            onDestroy();
        }
    }

    private void interact() {
        if (!dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 8, 12))
            || !dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_MOVE, 24, 9))
            || !dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_UP, 24, 9))) {
            throw new IllegalStateException("fixture touch did not reach the Activity");
        }
        running = false;
        onPause();
        if (dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 2, 2))) {
            throw new IllegalStateException("paused touch escaped Activity gate");
        }
        System.err.println("DDB Activity refused input while paused");
        running = true;
        onResume();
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
        onCreate(null);
        onStart();
        running = true;
        onResume();
    }

    private String finishCanvas() {
        ViewGroup content = (ViewGroup) window.getDecorView();
        if (content.getChildCount() == 0) throw new IllegalStateException("fixture Activity did not set a view");
        Canvas frame = new Canvas();
        content.draw(frame);
        return frame.ddbFinish();
    }
}
