package android.view;

import android.content.res.Resources;
import android.util.DisplayMetrics;

/** The window that DroidBridge shows, as if it were a whole screen. */
public final class Display {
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

    Display(Resources resources) { this.resources = resources; }

    public int getDisplayId() { return 0; }
    public int getRotation() { return Surface.ROTATION_0; }
    public int getWidth() { return resources.getDisplayMetrics().widthPixels; }
    public int getHeight() { return resources.getDisplayMetrics().heightPixels; }
    public void getMetrics(DisplayMetrics out) { out.setTo(resources.getDisplayMetrics()); }
    public void getRealMetrics(DisplayMetrics out) { getMetrics(out); }
    public Mode getMode() { return new Mode(getWidth(), getHeight()); }
    public Mode[] getSupportedModes() { return new Mode[] {getMode()}; }
}
