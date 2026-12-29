package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;

/** Its views lie on top of each other, each at the side that it wants. */
public class FrameLayout extends ViewGroup {
    public FrameLayout(Context context) { super(context); }
    public FrameLayout(Context context, AttributeSet attributes) { super(context, attributes); }
    public FrameLayout(Context context, AttributeSet attributes, int style) { super(context, attributes, style); }
    public FrameLayout(Context context, AttributeSet attributes, int style, int resource) { super(context, attributes, style, resource); }

    public static class LayoutParams extends ViewGroup.MarginLayoutParams {
        public static final int UNSPECIFIED_GRAVITY = -1;
        public int gravity = UNSPECIFIED_GRAVITY;

        public LayoutParams(int width, int height) { super(width, height); }
        public LayoutParams(int width, int height, int gravity) {
            super(width, height);
            this.gravity = gravity;
        }
        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray xml = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_gravity});
            gravity = xml.getInt(0, UNSPECIFIED_GRAVITY);
            xml.recycle();
        }
        public LayoutParams(ViewGroup.LayoutParams like) { super(like); }
        public LayoutParams(ViewGroup.MarginLayoutParams like) { super(like); }
        public LayoutParams(LayoutParams like) {
            super(like);
            gravity = like.gravity;
        }
    }

    @Override protected LayoutParams generateDefaultLayoutParams() { return new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT); }
    @Override public LayoutParams generateLayoutParams(AttributeSet attributes) { return new LayoutParams(getContext(), attributes); }
    @Override protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams like) {
        return like instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) like) : new LayoutParams(like);
    }
    @Override protected boolean checkLayoutParams(ViewGroup.LayoutParams params) { return params instanceof LayoutParams; }

    @Override protected void onMeasure(int widthSpec, int heightSpec) {
        int width = 0, height = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) continue;
            measureChildWithMargins(child, widthSpec, 0, heightSpec, 0);
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            width = Math.max(width, child.getMeasuredWidth() + params.leftMargin + params.rightMargin);
            height = Math.max(height, child.getMeasuredHeight() + params.topMargin + params.bottomMargin);
        }
        setMeasuredDimension(resolveSize(Math.max(width + getPaddingLeft() + getPaddingRight(), getSuggestedMinimumWidth()), widthSpec),
                resolveSize(Math.max(height + getPaddingTop() + getPaddingBottom(), getSuggestedMinimumHeight()), heightSpec));
    }

    @Override protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) continue;
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int gravity = params.gravity == LayoutParams.UNSPECIFIED_GRAVITY ? Gravity.LEFT | Gravity.TOP : params.gravity;
            int x = getPaddingLeft() + params.leftMargin
                    + shift(gravity, right - left - getPaddingLeft() - getPaddingRight() - params.leftMargin - params.rightMargin - child.getMeasuredWidth(), false);
            int y = getPaddingTop() + params.topMargin
                    + shift(gravity, bottom - top - getPaddingTop() - getPaddingBottom() - params.topMargin - params.bottomMargin - child.getMeasuredHeight(), true);
            child.layout(x, y, x + child.getMeasuredWidth(), y + child.getMeasuredHeight());
        }
    }
    /** How much of the room that is left goes before a view with this gravity. */
    static int shift(int gravity, int room, boolean down) {
        int side = gravity & (down ? Gravity.VERTICAL_GRAVITY_MASK : Gravity.HORIZONTAL_GRAVITY_MASK);
        if (side == (down ? Gravity.BOTTOM : Gravity.RIGHT)) return room;
        return side == (down ? Gravity.CENTER_VERTICAL : Gravity.CENTER_HORIZONTAL) ? room / 2 : 0;
    }
}
