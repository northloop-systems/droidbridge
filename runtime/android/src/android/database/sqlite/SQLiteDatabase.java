package android.database.sqlite;

import android.database.DatabaseErrorHandler;
import java.io.File;

/** There are no databases yet. Opening one fails as it would on a full disk, which apps expect. */
public class SQLiteDatabase extends SQLiteClosable {
    public interface CursorFactory { }

    private SQLiteDatabase() { }

    static SQLiteCantOpenDatabaseException none(String name) {
        return new SQLiteCantOpenDatabaseException("DroidBridge has no databases yet: " + name);
    }

    public static SQLiteDatabase openDatabase(String path, CursorFactory factory, int flags) { throw none(path); }
    public static SQLiteDatabase openDatabase(String path, CursorFactory factory, int flags, DatabaseErrorHandler handler) { throw none(path); }
    public static SQLiteDatabase openOrCreateDatabase(File file, CursorFactory factory) { throw none(file.getPath()); }
    public static SQLiteDatabase openOrCreateDatabase(String path, CursorFactory factory) { throw none(path); }
    public static SQLiteDatabase openOrCreateDatabase(String path, CursorFactory factory, DatabaseErrorHandler handler) { throw none(path); }
    public static SQLiteDatabase create(CursorFactory factory) { throw none("in memory"); }

    @Override protected void onAllReferencesReleased() { }
}
