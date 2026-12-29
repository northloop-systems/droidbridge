package android.view;

import android.content.Context;

/** How far and how long a finger may move, in pixels and milliseconds. The numbers are Android's own. */
public class ViewConfiguration {
    private final float density;

    public ViewConfiguration() { density = 1f; }
    private ViewConfiguration(Context context) { density = context.getResources().getDisplayMetrics().density; }

    public static ViewConfiguration get(Context context) { return new ViewConfiguration(context); }

    private int scaled(int size) { return (int) (size * density + 0.5f); }

    public static int getTapTimeout() { return 100; }
    public static int getLongPressTimeout() { return 400; }
    public static int getDoubleTapTimeout() { return 300; }
    public static int getJumpTapTimeout() { return 500; }
    public static int getPressedStateDuration() { return 64; }
    public static int getKeyRepeatTimeout() { return 400; }
    public static int getKeyRepeatDelay() { return 50; }
    public static long getZoomControlsTimeout() { return 3000; }
    public static long getDefaultActionModeHideDuration() { return 2000; }
    public static int getScrollBarSize() { return 4; }
    public static int getScrollBarFadeDuration() { return 250; }
    public static int getScrollDefaultDelay() { return 300; }
    public static int getFadingEdgeLength() { return 12; }
    public static int getEdgeSlop() { return 12; }
    public static int getTouchSlop() { return 8; }
    public static int getWindowTouchSlop() { return 16; }
    public static int getMinimumFlingVelocity() { return 50; }
    public static int getMaximumFlingVelocity() { return 8000; }
    public static float getScrollFriction() { return 0.015f; }

    public int getScaledTouchSlop() { return scaled(getTouchSlop()); }
    public int getScaledPagingTouchSlop() { return scaled(16); }
    public int getScaledDoubleTapSlop() { return scaled(100); }
    public int getScaledWindowTouchSlop() { return scaled(getWindowTouchSlop()); }
    public int getScaledHoverSlop() { return scaled(4); }
    public int getScaledEdgeSlop() { return scaled(getEdgeSlop()); }
    public int getScaledScrollBarSize() { return scaled(getScrollBarSize()); }
    public int getScaledFadingEdgeLength() { return scaled(getFadingEdgeLength()); }
    public int getScaledMinimumFlingVelocity() { return scaled(getMinimumFlingVelocity()); }
    public int getScaledMaximumFlingVelocity() { return scaled(getMaximumFlingVelocity()); }
    public int getScaledMinimumScalingSpan() { return scaled(170); }
    public int getScaledOverscrollDistance() { return 0; }
    public int getScaledOverflingDistance() { return scaled(6); }
    public float getScaledVerticalScrollFactor() { return 64 * density; }
    public float getScaledHorizontalScrollFactor() { return 64 * density; }
    public boolean hasPermanentMenuKey() { return false; }
}
