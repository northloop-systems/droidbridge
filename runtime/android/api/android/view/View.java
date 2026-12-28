package android.view;

import android.content.Context;
import android.graphics.Canvas;

public class View {
    private final Context context;
    ViewGroup parent;
    private ViewGroup.LayoutParams params;
    private boolean attached;
    private int width, height;

    public View(Context owner) {
        if (owner == null) throw new IllegalArgumentException("fixture view requires its context");
        context = owner;
    }

    public android.content.res.Resources getResources() { return context.getResources(); }
    private int systemUiVisibility;
    public void setSystemUiVisibility(int flags) { systemUiVisibility = flags; }
    public int getSystemUiVisibility() { return systemUiVisibility; }
    private int background;
    private boolean focused;
    public boolean requestFocus() { return focused = focusable; }
    public boolean hasFocus() { return focused; }
    public boolean isFocused() { return focused; }
    public void clearFocus() { focused = false; }
    private boolean focusable, touchFocusable;
    private CharSequence description;
    public void setBackgroundColor(int color) { background = color; }
    public void setFocusable(boolean value) { focusable = value; }
    public void setFocusableInTouchMode(boolean value) { touchFocusable = value; if (value) focusable = true; }
    public void setContentDescription(CharSequence value) { description = value; }
    public CharSequence getContentDescription() { return description; }
    private int id = -1;
    public void setId(int value) { id = value; }
    public int getId() { return id; }
    public Context getContext() { return context; }

    protected void onDraw(Canvas target) { }

    public final void draw(Canvas target) { onDraw(target); }

    public ViewParent getParent() { return parent; }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public boolean isAttachedToWindow() { return attached; }
    public ViewGroup.LayoutParams getLayoutParams() { return copyParams(params); }

    // Only width/height are represented in the bounded layout model.
    // Callers may edit their LayoutParams then submit them again; an external
    // mutable alias must never modify the previously committed layout.
    private static ViewGroup.LayoutParams copyParams(ViewGroup.LayoutParams source) {
        if (source == null) return null;
        if (source instanceof android.widget.FrameLayout.LayoutParams)
            return new android.widget.FrameLayout.LayoutParams(source.width, source.height);
        return new ViewGroup.LayoutParams(source.width, source.height);
    }

    private static void checkParam(int value) {
        if (value < ViewGroup.LayoutParams.WRAP_CONTENT || value > android.content.res.Resources.DDB_MAX_DIMENSION)
            throw new IllegalArgumentException("layout bounds");
    }

    private static int resolved(int requested, int available) {
        checkParam(requested);
        int result = requested >= 0 ? requested : available;
        if (result < 0 || result > android.content.res.Resources.DDB_MAX_DIMENSION) throw new IllegalArgumentException("layout bounds");
        return result;
    }

    public void setLayoutParams(ViewGroup.LayoutParams value) {
        Window.checkMutation();
        ViewGroup.LayoutParams next = copyParams(java.util.Objects.requireNonNull(value));
        int w = parent == null ? width : parent.getWidth();
        int h = parent == null ? height : parent.getHeight();
        preflight(w, h, next);
        params = next;
        if (attached && parent != null) resize(w, h);
    }

    final void preflight(int w, int h) { preflight(w, h, params); }

    final void preflight(int w, int h, ViewGroup.LayoutParams candidate) {
        int nextWidth = resolved(candidate == null ? -1 : candidate.width, w);
        int nextHeight = resolved(candidate == null ? -1 : candidate.height, h);
        validateLayout(nextWidth, nextHeight);
    }

    final void attach(int w, int h) {
        if (attached) throw new IllegalStateException("already attached");
        preflight(w, h);
        attached = true;
        try {
            resize(w, h);
        } catch (RuntimeException | Error failure) {
            detach();
            throw failure;
        }
    }

    final void resize(int w, int h) {
        preflight(w, h);
        width = resolved(params == null ? -1 : params.width, w);
        height = resolved(params == null ? -1 : params.height, h);
        update();
    }

    // Subclasses check the entire candidate layout before any publication.
    void validateLayout(int w, int h) { }

    final void detach() {
        if (!attached) return;
        try {
            disconnect();
        } finally {
            attached = false;
            width = height = 0;
        }
    }

    void update() { }
    void disconnect() { }
}
