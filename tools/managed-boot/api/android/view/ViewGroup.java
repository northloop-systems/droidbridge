package android.view;

import android.content.Context;
import android.graphics.Canvas;
import java.util.ArrayList;

public abstract class ViewGroup extends View implements ViewParent {
    private final ArrayList<View> children = new ArrayList<>();

    public static class LayoutParams {
        public static final int MATCH_PARENT = -1, WRAP_CONTENT = -2;
        public int width, height;
        public LayoutParams(int width, int height) {
            this.width = width;
            this.height = height;
        }
    }

    public ViewGroup(Context owner) { super(owner); }
    public void bringChildToFront(View child) {
        Window.checkMutation();
        if (children.remove(child)) children.add(child);
    }
    @Override public boolean requestFocus() {
        if (super.requestFocus()) return true;
        for (View child : children) if (child.requestFocus()) return true;
        return false;
    }
    @Override public boolean hasFocus() {
        if (super.hasFocus()) return true;
        for (View child : children) if (child.hasFocus()) return true;
        return false;
    }
    public int getChildCount() { return children.size(); }
    public View getChildAt(int index) {
        return index < 0 || index >= children.size() ? null : children.get(index);
    }

    final void validate(View child) {
        if (child == null || child.getContext() != getContext()) throw new IllegalArgumentException("view context");
        if (child.parent != null || child.isAttachedToWindow()) throw new IllegalStateException("view already owned");
        for (View v = this; v != null; v = v.parent)
            if (v == child) throw new IllegalArgumentException("cyclic view tree");
    }

    public void addView(View child) {
        addView(child, child.getLayoutParams() == null ? new LayoutParams(-1, -1) : child.getLayoutParams());
    }

    public void addView(View child, LayoutParams params) {
        Window.checkMutation();
        validate(child);
        child.preflight(getWidth(), getHeight(), java.util.Objects.requireNonNull(params));
        child.setLayoutParams(params);
        children.add(child);
        child.parent = this;
        try {
            if (isAttachedToWindow()) child.attach(getWidth(), getHeight());
        } catch (RuntimeException | Error failure) {
            children.remove(children.size() - 1);
            child.parent = null;
            throw failure;
        }
    }

    public void removeView(View child) {
        Window.checkMutation();
        if (child.parent != this) return;
        try {
            child.detach();
        } finally {
            children.removeIf(candidate -> candidate == child);
            child.parent = null;
        }
    }

    public void removeAllViews() {
        Window.checkMutation();
        while (!children.isEmpty()) removeView(children.get(children.size() - 1));
    }

    @Override void validateLayout(int w, int h) {
        for (View child : children) child.preflight(w, h);
    }

    @Override void update() {
        for (View child : children) {
            if (child.isAttachedToWindow()) child.resize(getWidth(), getHeight());
            else child.attach(getWidth(), getHeight());
        }
    }

    @Override void disconnect() {
        Throwable first = null;
        for (View child : children) {
            try {
                child.detach();
            } catch (RuntimeException | Error failure) {
                if (first == null) first = failure;
            }
        }
        if (first instanceof Error) throw (Error) first;
        if (first != null) throw (RuntimeException) first;
    }

    @Override protected void onDraw(Canvas target) {
        for (View child : children) child.draw(target);
    }
}
