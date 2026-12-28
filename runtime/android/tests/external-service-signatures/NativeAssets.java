package dev.ddb.external;
import android.content.res.AssetManager;
public final class NativeAssets {
    public static native void readVoid(AssetManager assets);
    public static native int color();
    public static native int stale();
}
