package android.util;

public class DisplayMetrics {
    public static final int DENSITY_DEFAULT = 160;
    public int widthPixels, heightPixels, densityDpi;
    public float density, scaledDensity, xdpi, ydpi;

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
