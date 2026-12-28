package android.database;
public abstract class ContentObserver {
    public ContentObserver(android.os.Handler handler) {}
    public boolean deliverSelfNotifications() { return false; }
    public void onChange(boolean selfChange) {}
}
