package android.hardware.display;

import android.content.Context;
import android.os.Handler;
import android.view.Display;

/** Has one display, which never changes, so nobody needs to be told. */
public final class DisplayManager {
    public interface DisplayListener {
        void onDisplayAdded(int id);
        void onDisplayRemoved(int id);
        void onDisplayChanged(int id);
    }

    private final Display display;

    DisplayManager(Context context) { display = new Display(context.getResources()); }

    public Display getDisplay(int id) { return id == Display.DEFAULT_DISPLAY ? display : null; }
    public Display[] getDisplays() { return new Display[] {display}; }
    /** Those of a kind would be further ones. */
    public Display[] getDisplays(String kind) { return kind == null ? getDisplays() : new Display[0]; }
    public void registerDisplayListener(DisplayListener listener, Handler handler) { }
    public void unregisterDisplayListener(DisplayListener listener) { }
}
