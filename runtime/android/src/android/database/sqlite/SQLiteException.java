package android.database.sqlite;

import android.database.SQLException;

public class SQLiteException extends SQLException {
    private static final long serialVersionUID = 1L;
    public SQLiteException() { }
    public SQLiteException(String message) { super(message); }
    public SQLiteException(String message, Throwable cause) { super(message, cause); }
}
