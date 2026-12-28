package android.view;

import android.content.Context;

/** The headless display has no orientation sensor and emits no rotation callbacks. */
public abstract class OrientationEventListener {
    public static final int ORIENTATION_UNKNOWN = -1;
    public OrientationEventListener(Context context) { this(context, 3); }
    public OrientationEventListener(Context context, int rate) {
        if (context == null) throw new NullPointerException("context");
    }
    public boolean canDetectOrientation() { return false; }
    public void enable() { }
    public void disable() { }
    public abstract void onOrientationChanged(int orientation);
}
