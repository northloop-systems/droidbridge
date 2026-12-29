package android.view;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Canvas;
import android.widget.FrameLayout;
import java.util.Objects;

/** A place in the window. Only the picture of a SurfaceView is ever shown. */
public class View {
    public static final int NO_ID = -1;

    private final Context context;
    ViewGroup parent;
    private ViewGroup.LayoutParams params;
    private boolean attached;
    private int width;
    private int height;
    private int id = NO_ID;
    private int systemUiVisibility;
    private boolean focusable;
    private boolean focused;
    private CharSequence description;

    public View(Context context) {
        if (context == null) throw new IllegalArgumentException("a view requires a context");
        this.context = context;
    }

    public Context getContext() { return context; }
    public Resources getResources() { return context.getResources(); }
    public ViewParent getParent() { return parent; }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public boolean isAttachedToWindow() { return attached; }

    public void setId(int value) { id = value; }
    public int getId() { return id; }
    public void setSystemUiVisibility(int flags) { systemUiVisibility = flags; }
    public int getSystemUiVisibility() { return systemUiVisibility; }
    public void setContentDescription(CharSequence value) { description = value; }
    public CharSequence getContentDescription() { return description; }
    public void setBackgroundColor(int color) { }

    public void setFocusable(boolean value) { focusable = value; }
    public void setFocusableInTouchMode(boolean value) { if (value) focusable = true; }
    public boolean requestFocus() { return focused = focusable; }
    public void clearFocus() { focused = false; }
    public boolean hasFocus() { return focused; }
    public boolean isFocused() { return focused; }

    protected void onDraw(Canvas target) { }
    public final void draw(Canvas target) { onDraw(target); }

    /** A copy: an app may change it, but only setLayoutParams puts that into effect. */
    public ViewGroup.LayoutParams getLayoutParams() { return copy(params); }
    public void setLayoutParams(ViewGroup.LayoutParams value) {
        Window.checkMutation();
        ViewGroup.LayoutParams next = copy(Objects.requireNonNull(value, "params"));
        int availableWidth = parent == null ? width : parent.getWidth();
        int availableHeight = parent == null ? height : parent.getHeight();
        preflight(availableWidth, availableHeight, next);
        params = next;
        if (attached && parent != null) resize(availableWidth, availableHeight);
    }

    private static ViewGroup.LayoutParams copy(ViewGroup.LayoutParams from) {
        if (from == null) return null;
        if (from instanceof FrameLayout.LayoutParams)
            return new FrameLayout.LayoutParams(from.width, from.height, ((FrameLayout.LayoutParams) from).gravity);
        return new ViewGroup.LayoutParams(from.width, from.height);
    }

    private static int resolve(int wanted, int available) {
        int result = wanted >= 0 ? wanted : available;
        if (wanted < ViewGroup.LayoutParams.WRAP_CONTENT || result < 0 || result > Resources.DDB_MAX_DIMENSION)
            throw new IllegalArgumentException("view size " + wanted + " of " + available);
        return result;
    }
    private static int resolveWidth(ViewGroup.LayoutParams params, int available) {
        return resolve(params == null ? ViewGroup.LayoutParams.MATCH_PARENT : params.width, available);
    }
    private static int resolveHeight(ViewGroup.LayoutParams params, int available) {
        return resolve(params == null ? ViewGroup.LayoutParams.MATCH_PARENT : params.height, available);
    }

    /** Refuses a size that this or a view inside could not have, before anything changes. */
    final void preflight(int availableWidth, int availableHeight) { preflight(availableWidth, availableHeight, params); }
    final void preflight(int availableWidth, int availableHeight, ViewGroup.LayoutParams candidate) {
        validateLayout(resolveWidth(candidate, availableWidth), resolveHeight(candidate, availableHeight));
    }

    final void attach(int availableWidth, int availableHeight) {
        if (attached) throw new IllegalStateException("view already attached");
        preflight(availableWidth, availableHeight);
        attached = true;
        try {
            resize(availableWidth, availableHeight);
        } catch (RuntimeException | Error failure) {
            detach();
            throw failure;
        }
    }

    final void resize(int availableWidth, int availableHeight) {
        preflight(availableWidth, availableHeight);
        width = resolveWidth(params, availableWidth);
        height = resolveHeight(params, availableHeight);
        update();
    }

    final void detach() {
        if (!attached) return;
        try {
            disconnect();
        } finally {
            attached = false;
            width = height = 0;
        }
    }

    /** Throws if this could not have the size. */
    void validateLayout(int candidateWidth, int candidateHeight) { }
    /** The size may have changed. */
    void update() { }
    /** The view is about to leave the window. */
    void disconnect() { }
}
