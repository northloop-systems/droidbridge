package android.view;

import android.graphics.Bitmap;
import android.os.Handler;
import java.util.Objects;

/** Always says that there is no picture yet, as Java cannot see what the ARM64 side draws. */
public final class PixelCopy {
    public static final int ERROR_SOURCE_NO_DATA = 3;

    public interface OnPixelCopyFinishedListener {
        void onPixelCopyFinished(int result);
    }

    private PixelCopy() { }

    public static void request(SurfaceView source, Bitmap destination, OnPixelCopyFinishedListener listener, Handler handler) {
        Objects.requireNonNull(source, "source");
        Objects.requireNonNull(destination, "destination");
        Objects.requireNonNull(listener, "listener");
        handler.post(() -> listener.onPixelCopyFinished(ERROR_SOURCE_NO_DATA));
    }
}
