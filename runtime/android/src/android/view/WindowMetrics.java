package android.view;

import android.graphics.Rect;

/** How large the window is. */
public final class WindowMetrics {
    private final Rect bounds;
    private final WindowInsets insets;

    public WindowMetrics(Rect bounds, WindowInsets insets) {
        this.bounds = new Rect(bounds);
        this.insets = insets;
    }
    public Rect getBounds() { return new Rect(bounds); }
    public WindowInsets getWindowInsets() { return insets; }
    public float getDensity() { return 1f; }
}
