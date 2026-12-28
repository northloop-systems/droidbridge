package dev.ddb.external;
import android.view.Surface;
public final class SurfaceRenderer {
    public static native void setColor(int color);
    public static native void presentVoid(Surface surface);
    public static native void presentInt(int value, Surface surface);
    public static native boolean presentBool(int value, Surface surface);
    public static native int status();
    public static native int staleWindowWidth();
}
