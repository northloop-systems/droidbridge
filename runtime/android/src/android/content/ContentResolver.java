package android.content;

import android.database.ContentObserver;
import android.net.Uri;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/** There are no other apps whose content could be read or change. */
public class ContentResolver {
    private final Set<ContentObserver> observers = ConcurrentHashMap.newKeySet();

    public void registerContentObserver(Uri uri, boolean notifyForDescendants, ContentObserver observer) { observers.add(observer); }
    public void unregisterContentObserver(ContentObserver observer) { observers.remove(observer); }
}
