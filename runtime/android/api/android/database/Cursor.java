package android.database;

/** Type identity for local provider method signatures. No cursor transport. */
public interface Cursor extends AutoCloseable {
    @Override void close();
}
