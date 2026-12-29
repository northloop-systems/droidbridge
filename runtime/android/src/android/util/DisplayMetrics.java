package android.util;

public class DisplayMetrics {
    public static final int DENSITY_DEFAULT = 160;

    public int widthPixels;
    public int heightPixels;
    public int densityDpi;
    public float density;
    public float scaledDensity;
    public float xdpi;
    public float ydpi;

    public void setTo(DisplayMetrics other) {
        widthPixels = other.widthPixels;
        heightPixels = other.heightPixels;
        densityDpi = other.densityDpi;
        density = other.density;
        scaledDensity = other.scaledDensity;
        xdpi = other.xdpi;
        ydpi = other.ydpi;
    }
}
