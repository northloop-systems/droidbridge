package android.view;

import android.content.Context;
import android.graphics.Canvas;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Views on top of each other, all at the upper left. */
public abstract class ViewGroup extends View implements ViewParent {
    private final List<View> children = new ArrayList<>();

    public static class LayoutParams {
        public static final int MATCH_PARENT = -1;
        public static final int WRAP_CONTENT = -2;
        public int width;
        public int height;

        public LayoutParams(int width, int height) {
            this.width = width;
            this.height = height;
        }
    }

    /** Nothing leaves this space around a view free yet. */
    public static class MarginLayoutParams extends LayoutParams {
        public int leftMargin;
        public int topMargin;
        public int rightMargin;
        public int bottomMargin;

        public MarginLayoutParams(int width, int height) { super(width, height); }
        public void setMargins(int left, int top, int right, int bottom) {
            leftMargin = left;
            topMargin = top;
            rightMargin = right;
            bottomMargin = bottom;
        }
    }

    public ViewGroup(Context context) { super(context); }

    public int getChildCount() { return children.size(); }
    public View getChildAt(int index) {
        return index < 0 || index >= children.size() ? null : children.get(index);
    }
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

    /** Refuses a view that cannot be put into this one. */
    final void validate(View child) {
        if (child == null || child.getContext() != getContext()) throw new IllegalArgumentException("view of another context");
        if (child.parent != null || child.isAttachedToWindow()) throw new IllegalStateException("view already has a parent");
        for (View view = this; view != null; view = view.parent)
            if (view == child) throw new IllegalArgumentException("view inside itself");
    }

    public void addView(View child) {
        LayoutParams own = child.getLayoutParams();
        addView(child, own == null ? new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT) : own);
    }
    public void addView(View child, LayoutParams params) {
        Window.checkMutation();
        validate(child);
        child.preflight(getWidth(), getHeight(), Objects.requireNonNull(params, "params"));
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
            children.remove(child);
            child.parent = null;
        }
    }
    public void removeAllViews() {
        Window.checkMutation();
        while (!children.isEmpty()) removeView(children.get(children.size() - 1));
    }

    @Override protected void onDraw(Canvas target) {
        for (View child : children) child.draw(target);
    }

    @Override void validateLayout(int candidateWidth, int candidateHeight) {
        for (View child : children) child.preflight(candidateWidth, candidateHeight);
    }
    @Override void update() {
        for (View child : children) {
            if (child.isAttachedToWindow()) child.resize(getWidth(), getHeight());
            else child.attach(getWidth(), getHeight());
        }
    }
    /** All of them, also when one fails. */
    @Override void disconnect() {
        RuntimeException failure = null;
        for (View child : children) {
            try {
                child.detach();
            } catch (RuntimeException error) {
                if (failure == null) failure = error;
                else failure.addSuppressed(error);
            }
        }
        if (failure != null) throw failure;
    }
}
