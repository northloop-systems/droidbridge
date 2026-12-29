package android.content;

import android.content.res.Configuration;

/** Hears of changes to the device. */
public interface ComponentCallbacks {
    void onConfigurationChanged(Configuration configuration);
    void onLowMemory();
}
