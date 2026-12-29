package android.database;

public class SQLException extends RuntimeException {
    private static final long serialVersionUID = 1L;
    public SQLException() { }
    public SQLException(String message) { super(message); }
    public SQLException(String message, Throwable cause) { super(message, cause); }
}
