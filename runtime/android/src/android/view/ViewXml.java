package android.view;

import android.R;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.res.TypedArray;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** The attributes that every view can have in XML. The numbers are places in the arrays. */
final class ViewXml {
    static final int ID = 0, TAG = 1, DESCRIPTION = 2, VISIBILITY = 3, ENABLED = 4, CLICKABLE = 5, FOCUSABLE = 6, FOCUSABLE_IN_TOUCH_MODE = 7,
            KEEP_SCREEN_ON = 8, ALPHA = 9, MIN_WIDTH = 10, MIN_HEIGHT = 11, ON_CLICK = 12, PADDING = 13;
    static final int[] VIEW = {R.attr.id, R.attr.tag, R.attr.contentDescription, R.attr.visibility, R.attr.enabled, R.attr.clickable, R.attr.focusable,
        R.attr.focusableInTouchMode, R.attr.keepScreenOn, R.attr.alpha, R.attr.minWidth, R.attr.minHeight, R.attr.onClick,
        R.attr.padding, R.attr.paddingHorizontal, R.attr.paddingVertical, R.attr.paddingLeft, R.attr.paddingTop, R.attr.paddingRight, R.attr.paddingBottom,
        R.attr.paddingStart, R.attr.paddingEnd};

    static final int WIDTH = 0, HEIGHT = 1, MARGIN = 2;
    static final int[] PLACE = {R.attr.layout_width, R.attr.layout_height,
        R.attr.layout_margin, R.attr.layout_marginHorizontal, R.attr.layout_marginVertical, R.attr.layout_marginLeft, R.attr.layout_marginTop,
        R.attr.layout_marginRight, R.attr.layout_marginBottom, R.attr.layout_marginStart, R.attr.layout_marginEnd};

    /** In the order of the numbers that XML has for them. */
    static final int[] VISIBILITIES = {View.VISIBLE, View.INVISIBLE, View.GONE};

    private ViewXml() { }

    /** Left, top, right and bottom of the nine attributes from here on, of which the first two kinds are for several sides. */
    static int[] sides(TypedArray xml, int from) {
        int[] sides = new int[4];
        for (int i = 0; i < sides.length; i++) {
            sides[i] = xml.getDimensionPixelSize(from + 3 + i, 0);
            if (i % 2 == 0) sides[i] = xml.getDimensionPixelSize(from + 7 + i / 2, sides[i]);
            sides[i] = xml.getDimensionPixelSize(from + 1 + i % 2, sides[i]);
            sides[i] = xml.getDimensionPixelSize(from, sides[i]);
        }
        return sides;
    }

    /** Calls the method with this name of the Activity around the view. */
    static View.OnClickListener caller(String name) {
        return view -> {
            for (Context context = view.getContext(); context != null; context = context instanceof ContextWrapper ? ((ContextWrapper) context).getBaseContext() : null) {
                try {
                    Method method = context.getClass().getMethod(name, View.class);
                    method.invoke(context, view);
                    return;
                } catch (NoSuchMethodException further) {
                    // The context inside may have it.
                } catch (IllegalAccessException | InvocationTargetException failure) {
                    throw new IllegalStateException("Could not execute method for android:onClick", failure);
                }
            }
            throw new IllegalStateException("Could not find method " + name + "(View) in a parent or ancestor Context for android:onClick");
        };
    }
}
