package android.view;

import android.content.res.Resources;
import android.util.DisplayMetrics;

public final class Display {
    public static final class Mode {
        private final int width, height;
        Mode(int width, int height) { this.width = width; this.height = height; }
        public int getPhysicalWidth() { return width; }
        public int getPhysicalHeight() { return height; }
        public int getModeId() { return 1; }
        public float getRefreshRate() { return 60f; }
    }
    public Mode getMode() { return new Mode(getWidth(), getHeight()); }
    public Mode[] getSupportedModes() { return new Mode[] { getMode() }; }
    private final Resources resources;

    Display(Resources resources) { this.resources = resources; }
    public void getMetrics(DisplayMetrics out) { out.setTo(resources.getDisplayMetrics()); }
    public void getRealMetrics(DisplayMetrics out) { getMetrics(out); }
    public int getWidth() { return resources.getDisplayMetrics().widthPixels; }
    public int getHeight() { return resources.getDisplayMetrics().heightPixels; }
    public int getRotation() { return Surface.ROTATION_0; }
    public int getDisplayId() { return 0; }
}
