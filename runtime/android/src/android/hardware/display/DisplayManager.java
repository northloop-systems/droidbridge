package android.hardware.display;

/** Only names the callbacks. The one display never changes. */
public final class DisplayManager {
    public interface DisplayListener {
        void onDisplayAdded(int id);
        void onDisplayRemoved(int id);
        void onDisplayChanged(int id);
    }
}
