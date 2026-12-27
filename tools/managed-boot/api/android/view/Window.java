package android.view;

import android.content.Context;
import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.os.Looper;
import android.widget.FrameLayout;

public final class Window {
    public static final int FEATURE_NO_TITLE = 1, FEATURE_ACTION_BAR = 8;
    private final WindowManager.LayoutParams attributes = new WindowManager.LayoutParams();
    private int appliedFlags;
    private boolean noTitle, contentInstalled;
    private final ViewGroup decor;
    private final Display display;
    private final WindowManager manager;
    static boolean dispatching;

    public Window(Context owner) {
        decor = new FrameLayout(owner);
        display = new Display(owner.getResources());
        manager = () -> display;
    }

    static void checkMutation() {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper() || dispatching)
            throw new IllegalStateException("window mutation requires main Looper outside surface dispatch");
    }

    public WindowManager.LayoutParams getAttributes() { return attributes; }

    public void setAttributes(WindowManager.LayoutParams params) {
        checkMutation();
        WindowManager.LayoutParams copy = new WindowManager.LayoutParams();
        copy.copyFrom(params);
        if (copy.width != ViewGroup.LayoutParams.MATCH_PARENT || copy.height != ViewGroup.LayoutParams.MATCH_PARENT
                || copy.x != 0 || copy.y != 0 || copy.gravity != 0 || copy.type != WindowManager.LayoutParams.TYPE_APPLICATION
                || copy.format != -1 || copy.screenOrientation != ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED)
            throw new UnsupportedOperationException("window layout outside fixed software display");
        if ((copy.flags & ~WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) != 0)
            throw new UnsupportedOperationException("unsupported software window flags");
        attributes.copyFrom(copy);
        appliedFlags = copy.flags;
        Context owner = decor.getContext();
        if (owner instanceof Activity) ((Activity)owner).onWindowAttributesChanged(attributes);
    }
    public void setFlags(int flags, int mask) {
        checkMutation();
        WindowManager.LayoutParams copy = new WindowManager.LayoutParams();
        copy.copyFrom(attributes);
        copy.flags = (copy.flags & ~mask) | (flags & mask);
        setAttributes(copy);
    }
    public void addFlags(int flags) { setFlags(flags, flags); }
    public void clearFlags(int flags) { setFlags(0, flags); }
    public void setLayout(int width, int height) {
        checkMutation();
        WindowManager.LayoutParams copy = new WindowManager.LayoutParams();
        copy.copyFrom(attributes);
        copy.width = width; copy.height = height;
        setAttributes(copy);
    }
    public boolean requestFeature(int feature) {
        checkMutation();
        if (contentInstalled) throw new IllegalStateException("requestFeature must precede content installation");
        if (feature != FEATURE_NO_TITLE) return false;
        noTitle = true;
        return true;
    }
    public boolean hasFeature(int feature) { return feature == FEATURE_NO_TITLE && noTitle; }
    public boolean ddbAcceptsTouch() { return (appliedFlags & WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE) == 0; }

    public View getDecorView() { return decor; }
    public WindowManager getWindowManager() { return manager; }

    public void setContentView(View view) {
        checkMutation();
        if (decor.getChildCount() == 1 && decor.getChildAt(0) == view) return;
        decor.validate(view);
        view.preflight(decor.getWidth(), decor.getHeight());
        decor.removeAllViews();
        decor.addView(view);
        contentInstalled = true;
    }

    public void addContentView(View view, ViewGroup.LayoutParams params) {
        decor.addView(view, params);
        contentInstalled = true;
    }

    public void ddbShow() {
        checkMutation();
        decor.attach(display.getWidth(), display.getHeight());
    }

    public void ddbResize(int width, int height) {
        checkMutation();
        if (width < 1 || height < 1 || width > 128 || height > 128)
            throw new IllegalArgumentException("display bounds");
        decor.preflight(width, height);
        decor.getContext().getResources().ddbResize(width, height);
        if (decor.isAttachedToWindow()) decor.resize(width, height);
    }

    public void ddbHide() {
        checkMutation();
        decor.detach();
    }
}
