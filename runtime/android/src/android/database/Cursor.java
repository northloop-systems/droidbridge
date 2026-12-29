package android.database;

/** Only named by the methods of a ContentProvider. */
public interface Cursor extends AutoCloseable {
    @Override void close();
}
