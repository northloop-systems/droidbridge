package android.content;
import android.database.ContentObserver;
public class ContentResolver {
    private final java.util.Set<ContentObserver> observers = new java.util.HashSet<>();
    public void registerContentObserver(android.net.Uri uri, boolean descendants, ContentObserver observer) { observers.add(observer); }
    public void unregisterContentObserver(ContentObserver observer) { observers.remove(observer); }
}
