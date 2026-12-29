package android.view;

/** Only what the ARM64 side looks for. It gets its frames from the bridge. */
public final class Choreographer {
    public interface FrameCallback {
        void doFrame(long frameTimeNanos);
    }

    private Choreographer() { }
}
