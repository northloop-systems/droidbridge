package android.content;

import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;

public abstract class ContentProvider {
    private Context context;
    private boolean created;

    public final Context getContext() { return context; }

    public void attachInfo(Context value, ProviderInfo info) {
        if (context != null || value == null || info == null || !info.enabled
                || info.exported || info.grantUriPermissions
                || !value.getPackageName().equals(info.packageName)) {
            throw new IllegalStateException("provider outside the supported local startup scope");
        }
        context = value;
        created = onCreate();
    }

    /** A false onCreate is not accepted as usable by the DDB startup gate. */
    public final boolean ddbCreated() { return created; }

    public abstract boolean onCreate();
    public abstract Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder);
    public abstract String getType(Uri uri);
    public abstract Uri insert(Uri uri, ContentValues values);
    public abstract int delete(Uri uri, String selection, String[] selectionArgs);
    public abstract int update(Uri uri, ContentValues values, String selection, String[] selectionArgs);
}
