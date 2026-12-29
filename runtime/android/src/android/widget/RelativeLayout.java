package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;
import java.util.HashSet;
import java.util.Set;

/** Its views are next to each other or at a side, as each says. */
public class RelativeLayout extends ViewGroup {
    public static final int TRUE = -1;
    public static final int LEFT_OF = 0;
    public static final int RIGHT_OF = 1;
    public static final int ABOVE = 2;
    public static final int BELOW = 3;
    public static final int ALIGN_BASELINE = 4;
    public static final int ALIGN_LEFT = 5;
    public static final int ALIGN_TOP = 6;
    public static final int ALIGN_RIGHT = 7;
    public static final int ALIGN_BOTTOM = 8;
    public static final int ALIGN_PARENT_LEFT = 9;
    public static final int ALIGN_PARENT_TOP = 10;
    public static final int ALIGN_PARENT_RIGHT = 11;
    public static final int ALIGN_PARENT_BOTTOM = 12;
    public static final int CENTER_IN_PARENT = 13;
    public static final int CENTER_HORIZONTAL = 14;
    public static final int CENTER_VERTICAL = 15;
    public static final int START_OF = 16;
    public static final int END_OF = 17;
    public static final int ALIGN_START = 18;
    public static final int ALIGN_END = 19;
    public static final int ALIGN_PARENT_START = 20;
    public static final int ALIGN_PARENT_END = 21;
    /** In the order of the rules. */
    private static final int[] XML = {android.R.attr.layout_toLeftOf, android.R.attr.layout_toRightOf, android.R.attr.layout_above, android.R.attr.layout_below,
        android.R.attr.layout_alignBaseline, android.R.attr.layout_alignLeft, android.R.attr.layout_alignTop, android.R.attr.layout_alignRight, android.R.attr.layout_alignBottom,
        android.R.attr.layout_alignParentLeft, android.R.attr.layout_alignParentTop, android.R.attr.layout_alignParentRight, android.R.attr.layout_alignParentBottom,
        android.R.attr.layout_centerInParent, android.R.attr.layout_centerHorizontal, android.R.attr.layout_centerVertical,
        android.R.attr.layout_toStartOf, android.R.attr.layout_toEndOf, android.R.attr.layout_alignStart, android.R.attr.layout_alignEnd,
        android.R.attr.layout_alignParentStart, android.R.attr.layout_alignParentEnd};

    public RelativeLayout(Context context) { super(context); }
    public RelativeLayout(Context context, AttributeSet attributes) { super(context, attributes); }
    public RelativeLayout(Context context, AttributeSet attributes, int style) { super(context, attributes, style); }
    public RelativeLayout(Context context, AttributeSet attributes, int style, int resource) { super(context, attributes, style, resource); }

    public static class LayoutParams extends ViewGroup.MarginLayoutParams {
        public boolean alignWithParent;
        /** The id of another view, TRUE, or 0. Start and end are left and right. */
        private final int[] rules = new int[XML.length];

        public LayoutParams(int width, int height) { super(width, height); }
        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray xml = context.obtainStyledAttributes(attributes, XML);
            for (int i = 0; i < XML.length; i++) rules[i] = xml.getResourceId(i, xml.getBoolean(i, false) ? TRUE : 0);
            xml.recycle();
        }
        public LayoutParams(ViewGroup.LayoutParams like) { super(like); }
        public LayoutParams(ViewGroup.MarginLayoutParams like) { super(like); }
        public LayoutParams(LayoutParams like) {
            super(like);
            alignWithParent = like.alignWithParent;
            System.arraycopy(like.rules, 0, rules, 0, rules.length);
        }
        public void addRule(int verb) { addRule(verb, TRUE); }
        public void addRule(int verb, int subject) { rules[verb] = subject; }
        public void removeRule(int verb) { rules[verb] = 0; }
        public int getRule(int verb) { return rules[verb]; }
        public int[] getRules() { return rules; }
        private int rule(int verb, int same) { return rules[same] != 0 ? rules[same] : rules[verb]; }
    }
    @Override protected ViewGroup.LayoutParams generateDefaultLayoutParams() { return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT); }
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
        Set<View> placed = new HashSet<>();
        for (int i = 0; i < getChildCount(); i++) place(getChildAt(i), placed, right - left - getPaddingRight(), bottom - top - getPaddingBottom());
    }
    /** After those that it is placed by. Views that depend on each other in a circle are where they were. */
    private void place(View child, Set<View> placed, int right, int bottom) {
        if (child.getVisibility() == GONE || !placed.add(child)) return;
        LayoutParams params = (LayoutParams) child.getLayoutParams();
        for (int rule : params.rules) if (other(rule) != null) place(other(rule), placed, right, bottom);
        View before = other(params.rule(RIGHT_OF, END_OF)), after = other(params.rule(LEFT_OF, START_OF));
        View from = other(params.rule(ALIGN_LEFT, ALIGN_START)), to = other(params.rule(ALIGN_RIGHT, ALIGN_END));
        int[] x = side(before == null ? null : (Integer) before.getRight(), after == null ? null : (Integer) after.getLeft(), from == null ? null : (Integer) from.getLeft(), to == null ? null : (Integer) to.getRight(),
                params.rule(ALIGN_PARENT_LEFT, ALIGN_PARENT_START) != 0, params.rule(ALIGN_PARENT_RIGHT, ALIGN_PARENT_END) != 0, params.rule(CENTER_IN_PARENT, CENTER_HORIZONTAL) != 0,
                getPaddingLeft(), right, params.leftMargin, params.rightMargin, child.getMeasuredWidth());
        View over = other(params.rules[BELOW]), under = other(params.rules[ABOVE]);
        View upper = other(params.rules[ALIGN_TOP] != 0 ? params.rules[ALIGN_TOP] : params.rules[ALIGN_BASELINE]), lower = other(params.rules[ALIGN_BOTTOM]);
        int[] y = side(over == null ? null : (Integer) over.getBottom(), under == null ? null : (Integer) under.getTop(), upper == null ? null : (Integer) upper.getTop(), lower == null ? null : (Integer) lower.getBottom(),
                params.rules[ALIGN_PARENT_TOP] != 0, params.rules[ALIGN_PARENT_BOTTOM] != 0, params.rule(CENTER_IN_PARENT, CENTER_VERTICAL) != 0,
                getPaddingTop(), bottom, params.topMargin, params.bottomMargin, child.getMeasuredHeight());
        if (x[1] - x[0] != child.getMeasuredWidth() || y[1] - y[0] != child.getMeasuredHeight())
            child.measure(MeasureSpec.makeMeasureSpec(x[1] - x[0], MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(y[1] - y[0], MeasureSpec.EXACTLY));
        child.layout(x[0], y[0], x[1], y[1]);
    }
    private View other(int id) {
        if (id == 0 || id == TRUE) return null;
        for (int i = 0; i < getChildCount(); i++) if (getChildAt(i).getId() == id && getChildAt(i).getVisibility() != GONE) return getChildAt(i);
        return null;
    }
    /** Where it begins and ends: held at one side, at both, or at none. */
    private static int[] side(Integer before, Integer after, Integer from, Integer to, boolean first, boolean last, boolean center, int start, int end, int lead, int trail, int size) {
        Integer begins = before != null ? before : from != null ? from : first ? (Integer) start : null;
        Integer ends = after != null ? after : to != null ? to : last ? (Integer) end : null;
        if (begins != null && ends != null) return new int[] {begins + lead, Math.max(begins + lead, ends - trail)};
        if (ends != null) return new int[] {ends - trail - size, ends - trail};
        int at = begins != null ? begins + lead : center ? start + (end - start - size) / 2 : start + lead;
        return new int[] {at, at + size};
    }
}
