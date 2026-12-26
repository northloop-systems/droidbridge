package android.view;

import android.content.res.Resources;
import android.util.DisplayMetrics;

public final class Display {
    private final Resources resources;

    Display(Resources resources) { this.resources = resources; }
    public void getMetrics(DisplayMetrics out) { out.setTo(resources.getDisplayMetrics()); }
    public void getRealMetrics(DisplayMetrics out) { getMetrics(out); }
    public int getWidth() { return resources.getDisplayMetrics().widthPixels; }
    public int getHeight() { return resources.getDisplayMetrics().heightPixels; }
    public int getRotation() { return Surface.ROTATION_0; }
    public int getDisplayId() { return 0; }
}
