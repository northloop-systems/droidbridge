package android.view;

import android.content.Context;
import android.os.Looper;
import android.widget.FrameLayout;

public final class Window {
    private WindowManager.LayoutParams attributes = new WindowManager.LayoutParams();
    public WindowManager.LayoutParams getAttributes() { return attributes; }
    public void setAttributes(WindowManager.LayoutParams params) { attributes = params; }
    public void setFlags(int flags, int mask) {
        attributes.flags = (attributes.flags & ~mask) | (flags & mask);
    }
    public void addFlags(int flags) { attributes.flags |= flags; }
    public void clearFlags(int flags) { attributes.flags &= ~flags; }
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

    public View getDecorView() { return decor; }
    public WindowManager getWindowManager() { return manager; }

    public void setContentView(View view) {
        checkMutation();
        if (decor.getChildCount() == 1 && decor.getChildAt(0) == view) return;
        decor.validate(view);
        view.preflight(decor.getWidth(), decor.getHeight());
        decor.removeAllViews();
        decor.addView(view);
    }

    public void addContentView(View view, ViewGroup.LayoutParams params) { decor.addView(view, params); }

    public void ddbShow() {
        checkMutation();
        decor.attach(display.getWidth(), display.getHeight());
    }

    public void ddbResize(int width, int height) {
        checkMutation();
        int max = android.content.res.Resources.DDB_MAX_DIMENSION;
        if (width < 1 || height < 1 || width > max || height > max)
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
