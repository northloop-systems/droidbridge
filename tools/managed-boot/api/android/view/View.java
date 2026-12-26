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

    public Context getContext() { return context; }

    protected void onDraw(Canvas target) { }

    public final void draw(Canvas target) { onDraw(target); }

    public ViewParent getParent() { return parent; }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public boolean isAttachedToWindow() { return attached; }
    public ViewGroup.LayoutParams getLayoutParams() { return params; }
    public void setLayoutParams(ViewGroup.LayoutParams value) {
        Window.checkMutation();
        params = java.util.Objects.requireNonNull(value);
        if (attached && parent != null) resize(parent.getWidth(), parent.getHeight());
    }

    final void attach(int w, int h) {
        if (attached) throw new IllegalStateException("already attached");
        attached = true;
        try {
            resize(w, h);
        } catch (RuntimeException | Error failure) {
            detach();
            throw failure;
        }
    }

    final void resize(int w, int h) {
        width = params != null && params.width >= 0 ? params.width : w;
        height = params != null && params.height >= 0 ? params.height : h;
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

    void update() { }
    void disconnect() { }
}
