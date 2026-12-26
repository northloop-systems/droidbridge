package android.content;

/** Type identity for local provider method signatures. No resolver or data transfer. */
public final class ContentValues {
    private ContentValues() { throw new UnsupportedOperationException("content resolver not available"); }
}
