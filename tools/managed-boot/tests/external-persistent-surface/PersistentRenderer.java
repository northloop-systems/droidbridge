package dev.ddb.external;
import android.view.Surface;
public final class PersistentRenderer {
    public static native void setColor(int color);
    public static native int bind(Surface surface);
    public static native int render(Surface surface);
    public static native int retire(Surface surface);
    public static native int suspendedWidth();
}
