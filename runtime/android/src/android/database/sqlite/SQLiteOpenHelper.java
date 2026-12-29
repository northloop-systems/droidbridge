package android.database.sqlite;

import android.content.Context;
import android.database.DatabaseErrorHandler;

/** Opens the database of an app when it is first wanted. */
public abstract class SQLiteOpenHelper implements AutoCloseable {
    private final String name;

    public SQLiteOpenHelper(Context context, String name, SQLiteDatabase.CursorFactory factory, int version) {
        this(context, name, factory, version, null);
    }
    public SQLiteOpenHelper(Context context, String name, SQLiteDatabase.CursorFactory factory, int version, DatabaseErrorHandler handler) {
        if (version < 1) throw new IllegalArgumentException("version " + version);
        this.name = name;
    }

    public String getDatabaseName() { return name; }
    public SQLiteDatabase getWritableDatabase() { throw SQLiteDatabase.none(name); }
    public SQLiteDatabase getReadableDatabase() { throw SQLiteDatabase.none(name); }
    public void setWriteAheadLoggingEnabled(boolean enabled) { }
    @Override public void close() { }

    public void onConfigure(SQLiteDatabase database) { }
    public abstract void onCreate(SQLiteDatabase database);
    public abstract void onUpgrade(SQLiteDatabase database, int from, int to);
    public void onDowngrade(SQLiteDatabase database, int from, int to) {
        throw new SQLiteException("Can't downgrade database from version " + from + " to " + to);
    }
    public void onOpen(SQLiteDatabase database) { }
}
