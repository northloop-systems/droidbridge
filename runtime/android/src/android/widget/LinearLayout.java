package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;

/** Its views are in a row or a column, and share what is left by their weights. */
public class LinearLayout extends ViewGroup {
    public static final int HORIZONTAL = 0;
    public static final int VERTICAL = 1;
    private int orientation = HORIZONTAL;
    private int gravity = Gravity.LEFT | Gravity.TOP;

    public LinearLayout(Context context) { super(context); }
    public LinearLayout(Context context, AttributeSet attributes) { this(context, attributes, 0, 0); }
    public LinearLayout(Context context, AttributeSet attributes, int style) { this(context, attributes, style, 0); }
    public LinearLayout(Context context, AttributeSet attributes, int style, int resource) {
        super(context, attributes, style, resource);
        if (attributes == null) return;
        TypedArray xml = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.gravity, android.R.attr.orientation});
        gravity = xml.getInt(0, gravity);
        orientation = xml.getInt(1, HORIZONTAL);
        xml.recycle();
    }

    public void setOrientation(int value) {
        orientation = value;
        requestLayout();
    }
    public int getOrientation() { return orientation; }
    public void setGravity(int value) {
        gravity = value;
        requestLayout();
    }
    public int getGravity() { return gravity; }

    public static class LayoutParams extends ViewGroup.MarginLayoutParams {
        public float weight;
        public int gravity = -1;

        public LayoutParams(int width, int height) { super(width, height); }
        public LayoutParams(int width, int height, float weight) {
            super(width, height);
            this.weight = weight;
        }
        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray xml = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_gravity, android.R.attr.layout_weight});
            gravity = xml.getInt(0, -1);
            weight = xml.getFloat(1, 0);
            xml.recycle();
        }
        public LayoutParams(ViewGroup.LayoutParams like) { super(like); }
        public LayoutParams(ViewGroup.MarginLayoutParams like) { super(like); }
        public LayoutParams(LayoutParams like) {
            super(like);
            weight = like.weight;
            gravity = like.gravity;
        }
    }
    @Override protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(orientation == VERTICAL ? LayoutParams.MATCH_PARENT : LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }
    @Override public LayoutParams generateLayoutParams(AttributeSet attributes) { return new LayoutParams(getContext(), attributes); }
    @Override protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams like) {
        return like instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) like) : new LayoutParams(like);
    }
    @Override protected boolean checkLayoutParams(ViewGroup.LayoutParams params) { return params instanceof LayoutParams; }

    @Override protected void onMeasure(int widthSpec, int heightSpec) {
        boolean column = orientation == VERTICAL;
        int length = 0, breadth = 0;
        float weights = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) continue;
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            weights += params.weight;
            measureChildWithMargins(child, widthSpec, column ? 0 : length, heightSpec, column ? length : 0);
            length += length(child, params, column);
            breadth = Math.max(breadth, length(child, params, !column));
        }
        int room = MeasureSpec.getSize(column ? heightSpec : widthSpec) - (column ? getPaddingTop() + getPaddingBottom() : getPaddingLeft() + getPaddingRight());
        if (weights > 0 && MeasureSpec.getMode(column ? heightSpec : widthSpec) == MeasureSpec.EXACTLY) {
            int left = room - length;
            for (int i = 0; i < getChildCount(); i++) {
                View child = getChildAt(i);
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                if (child.getVisibility() == GONE || params.weight == 0) continue;
                int share = Math.round(left * params.weight / weights);
                left -= share;
                weights -= params.weight;
                int size = Math.max(0, (column ? child.getMeasuredHeight() : child.getMeasuredWidth()) + share);
                int longSpec = MeasureSpec.makeMeasureSpec(size, MeasureSpec.EXACTLY);
                if (column) child.measure(getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight() + params.leftMargin + params.rightMargin, params.width), longSpec);
                else child.measure(longSpec, getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin, params.height));
                breadth = Math.max(breadth, length(child, params, !column));
            }
            length = room;
        }
        int width = (column ? breadth : length) + getPaddingLeft() + getPaddingRight(), height = (column ? length : breadth) + getPaddingTop() + getPaddingBottom();
        setMeasuredDimension(resolveSize(Math.max(width, getSuggestedMinimumWidth()), widthSpec), resolveSize(Math.max(height, getSuggestedMinimumHeight()), heightSpec));
    }
    private static int length(View child, LayoutParams params, boolean down) {
        return down ? child.getMeasuredHeight() + params.topMargin + params.bottomMargin : child.getMeasuredWidth() + params.leftMargin + params.rightMargin;
    }

    @Override protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        boolean column = orientation == VERTICAL;
        int length = 0;
        for (int i = 0; i < getChildCount(); i++) if (getChildAt(i).getVisibility() != GONE) length += length(getChildAt(i), (LayoutParams) getChildAt(i).getLayoutParams(), column);
        int width = right - left - getPaddingLeft() - getPaddingRight(), height = bottom - top - getPaddingTop() - getPaddingBottom();
        int x = getPaddingLeft() + (column ? 0 : FrameLayout.shift(gravity, width - length, false));
        int y = getPaddingTop() + (column ? FrameLayout.shift(gravity, height - length, true) : 0);
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) continue;
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int side = params.gravity < 0 ? gravity : params.gravity;
            int atX = x + params.leftMargin + (column ? FrameLayout.shift(side, width - length(child, params, false), false) : 0);
            int atY = y + params.topMargin + (column ? 0 : FrameLayout.shift(side, height - length(child, params, true), true));
            child.layout(atX, atY, atX + child.getMeasuredWidth(), atY + child.getMeasuredHeight());
            if (column) y += length(child, params, true);
            else x += length(child, params, false);
        }
    }
}
