package android.view;

public final class PixelCopy {
    public static final int ERROR_SOURCE_NO_DATA = 3;

    public static void request(SurfaceView source, android.graphics.Bitmap destination,
                               OnPixelCopyFinishedListener listener, android.os.Handler handler) {
        if (source == null || destination == null || listener == null || handler == null)
            throw new NullPointerException("PixelCopy argument");
        // Offline GLES capture has no readable Android surface buffer.
        handler.post(() -> listener.onPixelCopyFinished(ERROR_SOURCE_NO_DATA));
    }
    private PixelCopy() {}
    public interface OnPixelCopyFinishedListener {
        void onPixelCopyFinished(int copyResult);
    }
}
