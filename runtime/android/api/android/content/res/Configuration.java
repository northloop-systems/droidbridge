package android.content.res;

/** Fixture display density is one device-independent unit per pixel. */
public final class Configuration {
    public static final int ORIENTATION_UNDEFINED = 0, ORIENTATION_PORTRAIT = 1, ORIENTATION_LANDSCAPE = 2;
    public int orientation, densityDpi, smallestScreenWidthDp;
    public float fontScale = 1f;
    public int screenWidthDp;
    public int screenHeightDp;
}
