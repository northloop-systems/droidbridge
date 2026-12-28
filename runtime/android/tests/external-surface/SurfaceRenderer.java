package dev.ddb.external;
import android.view.Surface;

public final class SurfaceRenderer {
    public static native void setColor(int value);
    public static native int present(Surface surface);
    public static native int staleWindowWidth();
}
