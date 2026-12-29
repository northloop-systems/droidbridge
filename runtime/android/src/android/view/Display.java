package android.view;

import android.content.res.Resources;
import android.graphics.Point;
import android.graphics.Rect;
import android.util.DisplayMetrics;

/** The window that DroidBridge shows, as if it were a whole screen. */
public final class Display {
    public static final int DEFAULT_DISPLAY = 0;
    private static final float REFRESH_RATE = 60f;

    private final Resources resources;

    public static final class Mode {
        private final int width;
        private final int height;

        Mode(int width, int height) {
            this.width = width;
            this.height = height;
        }
        public int getModeId() { return 1; }
        public int getPhysicalWidth() { return width; }
        public int getPhysicalHeight() { return height; }
        public float getRefreshRate() { return REFRESH_RATE; }
    }

    public Display(Resources resources) { this.resources = resources; }

    public int getDisplayId() { return DEFAULT_DISPLAY; }
    public String getName() { return "DroidBridge"; }
    public boolean isValid() { return true; }
    public float getRefreshRate() { return REFRESH_RATE; }
    public float[] getSupportedRefreshRates() { return new float[] {REFRESH_RATE}; }
    public void getSize(Point out) { out.set(getWidth(), getHeight()); }
    public void getRealSize(Point out) { getSize(out); }
    public void getRectSize(Rect out) { out.set(0, 0, getWidth(), getHeight()); }
    public int getRotation() { return Surface.ROTATION_0; }
    public int getWidth() { return resources.getDisplayMetrics().widthPixels; }
    public int getHeight() { return resources.getDisplayMetrics().heightPixels; }
    public void getMetrics(DisplayMetrics out) { out.setTo(resources.getDisplayMetrics()); }
    public void getRealMetrics(DisplayMetrics out) { getMetrics(out); }
    public Mode getMode() { return new Mode(getWidth(), getHeight()); }
    public Mode[] getSupportedModes() { return new Mode[] {getMode()}; }
}
