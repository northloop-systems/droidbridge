package android.database;

import android.os.Handler;

/** Never called, as no content changes. */
public abstract class ContentObserver {
    public ContentObserver(Handler handler) { }
    public boolean deliverSelfNotifications() { return false; }
    public void onChange(boolean selfChange) { }
}
