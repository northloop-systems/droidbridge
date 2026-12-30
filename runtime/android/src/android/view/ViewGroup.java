package android.view;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.util.AttributeSet;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** A view with others inside. */
public abstract class ViewGroup extends View implements ViewParent, ViewManager {
    private final List<View> children = new ArrayList<>();
    /** Whoever took the last touch gets the rest of it. */
    private View touched;
    /** If the view that is touched does not want to lose it. */
    private boolean keeps;

    public static class LayoutParams {
        public static final int FILL_PARENT = -1;
        public static final int MATCH_PARENT = -1;
        public static final int WRAP_CONTENT = -2;
        public int width;
        public int height;

        LayoutParams() { }
        public LayoutParams(int width, int height) {
            this.width = width;
            this.height = height;
        }
        public LayoutParams(LayoutParams like) { this(like.width, like.height); }
        public LayoutParams(Context context, AttributeSet attributes) {
            TypedArray xml = context.obtainStyledAttributes(attributes, ViewXml.PLACE);
            width = xml.getLayoutDimension(ViewXml.WIDTH, WRAP_CONTENT);
            height = xml.getLayoutDimension(ViewXml.HEIGHT, WRAP_CONTENT);
            xml.recycle();
        }
    }

    public static class MarginLayoutParams extends LayoutParams {
        public int leftMargin;
        public int topMargin;
        public int rightMargin;
        public int bottomMargin;

        public MarginLayoutParams(int width, int height) { super(width, height); }
        public MarginLayoutParams(LayoutParams like) { super(like); }
        public MarginLayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray xml = context.obtainStyledAttributes(attributes, ViewXml.PLACE);
            int[] margins = ViewXml.sides(xml, ViewXml.MARGIN);
            leftMargin = margins[0];
            topMargin = margins[1];
            rightMargin = margins[2];
            bottomMargin = margins[3];
            xml.recycle();
        }
        public MarginLayoutParams(MarginLayoutParams like) {
            super(like);
            leftMargin = like.leftMargin;
            topMargin = like.topMargin;
            rightMargin = like.rightMargin;
            bottomMargin = like.bottomMargin;
        }
        public void setMargins(int left, int top, int right, int bottom) {
            leftMargin = left;
            topMargin = top;
            rightMargin = right;
            bottomMargin = bottom;
        }
        public void setMarginStart(int value) { leftMargin = value; }
        public void setMarginEnd(int value) { rightMargin = value; }
        public int getMarginStart() { return leftMargin; }
        public int getMarginEnd() { return rightMargin; }
    }

    public ViewGroup(Context context) { super(context); }
    public ViewGroup(Context context, AttributeSet attributes) { super(context, attributes); }
    public ViewGroup(Context context, AttributeSet attributes, int style) { super(context, attributes, style); }
    public ViewGroup(Context context, AttributeSet attributes, int style, int resource) { super(context, attributes, style, resource); }

    public int getChildCount() { return children.size(); }
    public View getChildAt(int index) { return index < 0 || index >= children.size() ? null : children.get(index); }
    public int indexOfChild(View child) { return children.indexOf(child); }
    @Override public void bringChildToFront(View child) {
        checkThread();
        if (children.remove(child)) children.add(child);
    }
    @Override View tagged(Object wanted) {
        View found = super.tagged(wanted);
        for (int i = 0; found == null && i < getChildCount(); i++) found = getChildAt(i).tagged(wanted);
        return found;
    }
    @Override <T extends View> T find(int wanted) {
        T found = super.find(wanted);
        for (int i = 0; found == null && i < children.size(); i++) found = children.get(i).find(wanted);
        return found;
    }

    @Override public boolean requestFocus(int direction, Rect from) {
        if (super.requestFocus(direction, from)) return true;
        for (View child : children) if (child.requestFocus(direction, from)) return true;
        return false;
    }
    @Override public boolean hasFocus() { return findFocus() != null; }
    @Override public View findFocus() {
        View found = super.findFocus();
        for (int i = 0; found == null && i < children.size(); i++) found = children.get(i).findFocus();
        return found;
    }
    public View getFocusedChild() {
        for (View child : children) if (child.hasFocus()) return child;
        return null;
    }
    @Override public void dispatchWindowFocusChanged(boolean value) {
        super.dispatchWindowFocusChanged(value);
        for (View child : new ArrayList<>(children)) child.dispatchWindowFocusChanged(value);
    }

    // Touches go to the view on top that is there, and are the group's own if nobody wants them.
    public boolean onInterceptTouchEvent(MotionEvent event) { return false; }
    @Override public void requestDisallowInterceptTouchEvent(boolean refuse) {
        keeps = refuse;
        if (getParent() != null) getParent().requestDisallowInterceptTouchEvent(refuse);
    }
    @Override public boolean dispatchTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            touched = null;
            keeps = false;
            if (!onInterceptTouchEvent(event)) for (int i = children.size() - 1; i >= 0; i--) {
                View child = children.get(i);
                if (child.getVisibility() != VISIBLE || !covers(child, event) || !give(child, event, false)) continue;
                touched = child;
                return true;
            }
        } else if (touched != null) {
            if (keeps || !onInterceptTouchEvent(event)) return give(touched, event, false);
            // From now on this group wants them itself.
            MotionEvent cancel = MotionEvent.obtain(event);
            cancel.setAction(MotionEvent.ACTION_CANCEL);
            give(touched, cancel, false);
            touched = null;
            return true;
        }
        return super.dispatchTouchEvent(event);
    }
    /** As the view inside sees it, whose own corner is the beginning. */
    private static boolean give(View child, MotionEvent event, boolean generic) {
        int left = child.getLeft(), top = child.getTop();
        event.offsetLocation(-left, -top);
        try {
            return generic ? child.dispatchGenericMotionEvent(event) : child.dispatchTouchEvent(event);
        } finally {
            event.offsetLocation(left, top);
        }
    }
    private static boolean covers(View child, MotionEvent event) {
        return event.getX() >= child.getLeft() && event.getX() < child.getRight() && event.getY() >= child.getTop() && event.getY() < child.getBottom();
    }
    @Override public boolean dispatchGenericMotionEvent(MotionEvent event) {
        for (int i = children.size() - 1; i >= 0; i--) {
            View child = children.get(i);
            if (child.getVisibility() == VISIBLE && covers(child, event) && give(child, event, true)) return true;
        }
        return super.dispatchGenericMotionEvent(event);
    }
    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        View child = getFocusedChild();
        return child != null && child.dispatchKeyEvent(event) || super.dispatchKeyEvent(event);
    }

    /** Refuses a view that cannot be put into this one. */
    final void validate(View child) {
        if (child == null) throw new IllegalArgumentException("Cannot add a null child view to a ViewGroup");
        if (child.parent != null || child.isAttachedToWindow())
            throw new IllegalStateException("The specified child already has a parent. You must call removeView() on the child's parent first.");
        for (View view = this; view != null; view = view.parent)
            if (view == child) throw new IllegalArgumentException("view inside itself");
    }
    /** In a window, only the main thread may change views, and no surface callback may. */
    final void checkThread() { if (isAttachedToWindow()) Window.checkMutation(); }

    protected LayoutParams generateDefaultLayoutParams() { return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT); }
    public LayoutParams generateLayoutParams(AttributeSet attributes) { return new LayoutParams(getContext(), attributes); }
    protected LayoutParams generateLayoutParams(LayoutParams like) { return like; }
    protected boolean checkLayoutParams(LayoutParams params) { return params != null; }

    public void addView(View child) { addView(child, -1); }
    public void addView(View child, int index) {
        if (child == null) throw new IllegalArgumentException("Cannot add a null child view to a ViewGroup");
        LayoutParams own = child.getLayoutParams();
        addView(child, index, own == null ? generateDefaultLayoutParams() : own);
    }
    public void addView(View child, int width, int height) {
        LayoutParams params = generateDefaultLayoutParams();
        params.width = width;
        params.height = height;
        addView(child, -1, params);
    }
    @Override public void addView(View child, LayoutParams params) { addView(child, -1, params); }
    public void addView(View child, int index, LayoutParams params) {
        checkThread();
        validate(child);
        Objects.requireNonNull(params, "params");
        child.setLayoutParams(checkLayoutParams(params) ? params : generateLayoutParams(params));
        if (index < 0) children.add(child);
        else children.add(index, child);
        child.parent = this;
        try {
            if (isAttachedToWindow()) child.attach(root());
            requestLayout();
        } catch (RuntimeException | Error failure) {
            forget(child);
            throw failure;
        }
        onViewAdded(child);
    }
    @Override public void updateViewLayout(View child, LayoutParams params) { child.setLayoutParams(params); }
    public void onViewAdded(View child) { }
    public void onViewRemoved(View child) { }

    private void forget(View child) {
        try {
            child.detach();
        } finally {
            children.remove(child);
            child.parent = null;
            if (touched == child) touched = null;
        }
    }
    @Override public void removeView(View child) {
        checkThread();
        if (child == null || child.getParent() != this) return;
        forget(child);
        onViewRemoved(child);
        requestLayout();
    }
    public void removeViewAt(int index) { removeView(children.get(index)); }
    public void removeViewInLayout(View child) { removeView(child); }
    public void removeAllViews() {
        checkThread();
        while (!children.isEmpty()) removeView(children.get(children.size() - 1));
    }
    public void removeAllViewsInLayout() { removeAllViews(); }

    @Override protected void dispatchDraw(Canvas target) { for (View child : children) child.draw(target); }
    @Override public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
        WindowInsets left = super.dispatchApplyWindowInsets(insets);
        for (View child : new ArrayList<>(children)) child.dispatchApplyWindowInsets(left);
        return left;
    }

    public static int getChildMeasureSpec(int spec, int used, int wanted) {
        int kind = MeasureSpec.getMode(spec), room = Math.max(0, MeasureSpec.getSize(spec) - used);
        if (wanted >= 0) return MeasureSpec.makeMeasureSpec(wanted, MeasureSpec.EXACTLY);
        if (kind == MeasureSpec.UNSPECIFIED) return MeasureSpec.makeMeasureSpec(room, kind);
        return MeasureSpec.makeMeasureSpec(room, wanted == LayoutParams.MATCH_PARENT ? kind : MeasureSpec.AT_MOST);
    }
    protected void measureChild(View child, int widthSpec, int heightSpec) {
        LayoutParams params = child.getLayoutParams();
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight(), params.width),
                getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom(), params.height));
    }
    protected void measureChildWithMargins(View child, int widthSpec, int usedWidth, int heightSpec, int usedHeight) {
        MarginLayoutParams params = (MarginLayoutParams) child.getLayoutParams();
        child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight() + params.leftMargin + params.rightMargin + usedWidth, params.width),
                getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin + usedHeight, params.height));
    }
    protected void measureChildren(int widthSpec, int heightSpec) {
        for (View child : new ArrayList<>(children)) if (child.getVisibility() != GONE) measureChild(child, widthSpec, heightSpec);
    }
    /** Groups that say nothing else put all of their views at the upper left. */
    @Override protected void onMeasure(int widthSpec, int heightSpec) {
        measureChildren(widthSpec, heightSpec);
        super.onMeasure(widthSpec, heightSpec);
    }
    @Override protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        for (View child : new ArrayList<>(children))
            if (child.getVisibility() != GONE) child.layout(getPaddingLeft(), getPaddingTop(), getPaddingLeft() + child.getMeasuredWidth(), getPaddingTop() + child.getMeasuredHeight());
    }

    @Override void attach(Root window) {
        super.attach(window);
        for (View child : new ArrayList<>(children)) if (!child.isAttachedToWindow()) child.attach(window);
    }
    @Override void placed() { for (View child : new ArrayList<>(children)) child.placed(); }
    /** All of them, also when one fails. */
    @Override void disconnect() {
        RuntimeException failure = null;
        for (View child : new ArrayList<>(children)) {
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
