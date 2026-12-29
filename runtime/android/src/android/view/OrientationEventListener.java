package android.view;

import android.content.Context;
import java.util.Objects;

/** Never called, as there is no sensor. */
public abstract class OrientationEventListener {
    public static final int ORIENTATION_UNKNOWN = -1;
    private static final int SENSOR_DELAY_NORMAL = 3;

    public OrientationEventListener(Context context) { this(context, SENSOR_DELAY_NORMAL); }
    public OrientationEventListener(Context context, int rate) { Objects.requireNonNull(context, "context"); }

    public boolean canDetectOrientation() { return false; }
    public void enable() { }
    public void disable() { }
    public abstract void onOrientationChanged(int orientation);
}
