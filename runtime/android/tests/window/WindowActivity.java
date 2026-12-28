package org.northloop.window;

import android.app.Activity;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Looper;
import android.util.DisplayMetrics;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.ViewGroup;
import android.widget.FrameLayout;

@SuppressWarnings("deprecation")
public final class WindowActivity extends Activity implements SurfaceHolder.Callback {
    private FrameLayout root;
    private SurfaceView view;
    private Surface current, retired;
    private String events = "";
    private boolean resumed;

    private static void check(boolean ok) {
        if (!ok || Looper.myLooper() != Looper.getMainLooper()) throw new AssertionError("window contract");
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        root = new FrameLayout(this);
        setContentView(root);
        check(root.getParent() == getWindow().getDecorView());
        check(getSystemService(WINDOW_SERVICE) == getWindowManager());
        metrics(32, 24);
        install();
    }

    private void install() {
        view = new SurfaceView(this);
        SurfaceHolder holder = view.getHolder();
        check(!holder.getSurface().isValid());
        holder.addCallback(this);
        holder.addCallback(this);
        root.addView(view);
    }

    private void metrics(int w, int h) {
        DisplayMetrics out = new DisplayMetrics();
        getWindowManager().getDefaultDisplay().getRealMetrics(out);
        Configuration config = getResources().getConfiguration();
        check(out.widthPixels == w && out.heightPixels == h && out.density == 1f
            && out.densityDpi == 160 && out.xdpi == 160 && out.ydpi == 160
            && config.densityDpi == out.densityDpi && config.screenWidthDp == w
            && config.screenHeightDp == h && config.orientation == Configuration.ORIENTATION_LANDSCAPE
            && getResources().getDisplayMetrics().widthPixels == w);
    }

    @Override protected void onResume() { super.onResume(); resumed = true; }
    @Override protected void onPause() { resumed = false; super.onPause(); }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        current = holder.getSurface();
        check(resumed && holder.isCreating() && current.isValid() && current != retired);
        events += "C";
    }

    @Override public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
        check(resumed && current == holder.getSurface() && current.isValid() && format == 1
            && holder.getSurfaceFrame().width() == w && holder.getSurfaceFrame().height() == h);
        events += w + "x" + h;
    }

    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        check(current == holder.getSurface() && current.isValid() && !holder.isCreating());
        retired = current;
        events += resumed ? "R" : "D";
    }

    @Override public boolean onTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            SurfaceHolder holder = view.getHolder();
            try {
                holder.setFixedSize(129, 1);
                throw new AssertionError("oversize accepted");
            } catch (IllegalArgumentException expected) { }
            // Rejected layout changes must leave the prior View dimensions,
            // committed layout values, surface generation and callbacks intact.
            String before = events;
            ViewGroup.LayoutParams rejected = view.getLayoutParams();
            rejected.width = 129;
            rejected.height = 12;
            try {
                view.setLayoutParams(rejected);
                throw new AssertionError("oversize view accepted");
            } catch (IllegalArgumentException expected) { }
            check(view.getWidth() == 32 && view.getHeight() == 24
                && view.getLayoutParams().width == -1 && view.getLayoutParams().height == -1
                && holder.getSurface() == current && current.isValid()
                && holder.getSurfaceFrame().width() == 32 && holder.getSurfaceFrame().height() == 24
                && events.equals(before));
            try {
                root.setLayoutParams(new ViewGroup.LayoutParams(16, 129));
                throw new AssertionError("oversize parent accepted");
            } catch (IllegalArgumentException expected) { }
            check(root.getWidth() == 32 && root.getHeight() == 24
                && view.getWidth() == 32 && view.getHeight() == 24
                && holder.getSurface() == current && events.equals(before));
            holder.setFixedSize(16, 12);
            holder.setFixedSize(16, 12);
            holder.setSizeFromLayout();
            root.removeView(view);
            check(view.getParent() == null && !retired.isValid());
            install();
        }
        return true;
    }

    @Override public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        metrics(40, 30);
        check(config.screenWidthDp == 40 && view.getHeight() == 30 && !retired.isValid());
    }

    @Override protected void onDestroy() {
        check(!current.isValid() && events.equals("C32x2416x1232x24RC32x2440x30D"));
        System.out.println("Verified window callbacks " + events);
        super.onDestroy();
    }
}
