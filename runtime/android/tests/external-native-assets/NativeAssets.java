package dev.ddb.external;
import android.content.res.AssetManager;

public final class NativeAssets {
    public static native int read(AssetManager manager);
    public static native int stale();
}
