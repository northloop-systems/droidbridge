package android.view;

import android.content.Context;
import android.graphics.Rect;
import android.os.Looper;
import android.widget.FrameLayout;

public final class Window {
    public static final int FEATURE_NO_TITLE = 1;
    public static final int ID_ANDROID_CONTENT = 0x01020002;

    /** While callbacks run, which must not change the window under them. */
    static boolean dispatching;

    /** What Android asks the owner of a window. */
    public interface Callback {
        boolean dispatchKeyEvent(KeyEvent event);
        boolean dispatchTouchEvent(MotionEvent event);
        boolean dispatchGenericMotionEvent(MotionEvent event);
        void onContentChanged();
        void onWindowFocusChanged(boolean focused);
        void onAttachedToWindow();
        void onDetachedFromWindow();
        void onWindowAttributesChanged(WindowManager.LayoutParams attributes);
    }

    private final Context context;
    private final ViewGroup decor;
    private final Display display;
    private final WindowManager manager = new Manager();
    private final WindowInsetsController bars = new Bars();
    private WindowManager.LayoutParams attributes = new WindowManager.LayoutParams();
    private Callback callback;
    private CharSequence title;
    private Root root;

    /** An app's further windows are views over its first one. */
    private final class Manager implements WindowManager {
        @Override public Display getDefaultDisplay() { return display; }
        @Override public WindowMetrics getCurrentWindowMetrics() {
            return new WindowMetrics(new Rect(0, 0, display.getWidth(), display.getHeight()), new WindowInsets());
        }
        @Override public WindowMetrics getMaximumWindowMetrics() { return getCurrentWindowMetrics(); }
        @Override public void addView(View view, ViewGroup.LayoutParams params) { decor.addView(view, params); }
        @Override public void updateViewLayout(View view, ViewGroup.LayoutParams params) { decor.updateViewLayout(view, params); }
        @Override public void removeView(View view) { decor.removeView(view); }
        @Override public void removeViewImmediate(View view) { decor.removeView(view); }
    }

    /** There are no bars that could be shown. */
    private static final class Bars implements WindowInsetsController {
        private int behavior;
        private int appearance;
        @Override public void show(int types) { }
        @Override public void hide(int types) { }
        @Override public void setSystemBarsBehavior(int value) { behavior = value; }
        @Override public int getSystemBarsBehavior() { return behavior; }
        @Override public void setSystemBarsAppearance(int value, int mask) { appearance = appearance & ~mask | value & mask; }
        @Override public int getSystemBarsAppearance() { return appearance; }
    }

    public Window(Context context) {
        this.context = context;
        decor = new FrameLayout(context);
        decor.setId(ID_ANDROID_CONTENT);
        display = new Display(context.getResources());
    }

    public static Window ddbFor(Context context, Callback owner) {
        Window window = new Window(context);
        window.setCallback(owner);
        return window;
    }

    static void checkMutation() {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper() || dispatching)
            throw new IllegalStateException("views may only be changed on the main thread, and not in a surface callback");
    }

    public Context getContext() { return context; }
    public View getDecorView() { return decor; }
    public View peekDecorView() { return decor; }
    public <T extends View> T findViewById(int id) { return decor.findViewById(id); }
    public LayoutInflater getLayoutInflater() { return LayoutInflater.from(context); }
    public WindowManager getWindowManager() { return manager; }
    public WindowInsetsController getInsetsController() { return bars; }
    public Callback getCallback() { return callback; }
    public void setCallback(Callback value) { callback = value; }
    public void setTitle(CharSequence value) { title = value; }
    public CharSequence ddbTitle() { return title; }
    public View getCurrentFocus() { return decor.findFocus(); }
    public boolean isActive() { return root != null; }
    public boolean requestFeature(int feature) { return feature == FEATURE_NO_TITLE; }
    public WindowManager.LayoutParams getAttributes() { return attributes; }
    public void setAttributes(WindowManager.LayoutParams value) { attributes = value; }
    public void setFlags(int flags, int mask) { attributes.flags = (attributes.flags & ~mask) | (flags & mask); }
    public void addFlags(int flags) { setFlags(flags, flags); }
    public void clearFlags(int flags) { setFlags(0, flags); }
    public void setSoftInputMode(int mode) { attributes.softInputMode = mode; }
    public void setLayout(int width, int height) {
        attributes.width = width;
        attributes.height = height;
    }
    public void setGravity(int gravity) { attributes.gravity = gravity; }

    public void setContentView(View view) {
        setContentView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }
    public void setContentView(View view, ViewGroup.LayoutParams params) {
        decor.checkThread();
        if (decor.getChildCount() == 1 && decor.getChildAt(0) == view) return;
        decor.validate(view);
        decor.removeAllViews();
        decor.addView(view, params);
        if (callback != null) callback.onContentChanged();
    }
    public void addContentView(View view, ViewGroup.LayoutParams params) { decor.addView(view, params); }

    public void ddbShow() {
        checkMutation();
        if (root != null) throw new IllegalStateException("window already attached");
        root = new Root(decor, display);
        root.focused = true;
        decor.attach(root);
        decor.dispatchApplyWindowInsets(new WindowInsets());
        root.now();
    }
    public void ddbFocus(boolean focused) {
        if (root == null) return;
        root.focused = focused;
        decor.dispatchWindowFocusChanged(focused);
        root.observer.focus(focused);
    }
    public void ddbHide() {
        checkMutation();
        try {
            decor.detach();
        } finally {
            root = null;
        }
    }
}
