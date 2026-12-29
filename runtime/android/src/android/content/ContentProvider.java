package android.content;

import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;

/** Created before the Application is, which is why libraries have one. No other app can use it. */
public abstract class ContentProvider {
    private Context context;

    public final Context getContext() { return context; }

    public void attachInfo(Context value, ProviderInfo info) {
        if (context != null || value == null || info == null || !info.enabled
                || !value.getPackageName().equals(info.packageName)) {
            throw new IllegalStateException("provider is not one of this app's own, or was attached before");
        }
        context = value;
        onCreate();
    }

    /** Android does not look at the answer, and some libraries always say no. */
    public abstract boolean onCreate();
    public abstract Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder);
    public abstract String getType(Uri uri);
    public abstract Uri insert(Uri uri, ContentValues values);
    public abstract int delete(Uri uri, String selection, String[] selectionArgs);
    public abstract int update(Uri uri, ContentValues values, String selection, String[] selectionArgs);
}
