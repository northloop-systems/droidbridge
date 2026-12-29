package android.database.sqlite;

public class SQLiteCantOpenDatabaseException extends SQLiteException {
    private static final long serialVersionUID = 1L;
    public SQLiteCantOpenDatabaseException() { }
    public SQLiteCantOpenDatabaseException(String message) { super(message); }
}
