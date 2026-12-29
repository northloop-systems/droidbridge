package android.view;

import android.content.Context;
import android.os.Looper;
import android.widget.FrameLayout;

public final class Window {
    public static final int FEATURE_NO_TITLE = 1;

    /** While callbacks run, which must not change the window under them. */
    static boolean dispatching;

    private final ViewGroup decor;
    private final Display display;
    private final WindowManager manager;
    private WindowManager.LayoutParams attributes = new WindowManager.LayoutParams();

    public Window(Context context) {
        decor = new FrameLayout(context);
        display = new Display(context.getResources());
        manager = () -> display;
    }

    static void checkMutation() {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper() || dispatching)
            throw new IllegalStateException("views may only be changed on the main thread, and not in a surface callback");
    }

    public View getDecorView() { return decor; }
    public WindowManager getWindowManager() { return manager; }
    public WindowManager.LayoutParams getAttributes() { return attributes; }
    public void setAttributes(WindowManager.LayoutParams value) { attributes = value; }
    public void setFlags(int flags, int mask) { attributes.flags = (attributes.flags & ~mask) | (flags & mask); }
    public void addFlags(int flags) { setFlags(flags, flags); }
    public void clearFlags(int flags) { setFlags(0, flags); }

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
    public void ddbHide() {
        checkMutation();
        decor.detach();
    }
}
