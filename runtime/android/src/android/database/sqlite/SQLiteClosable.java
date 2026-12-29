package android.database.sqlite;

import java.io.Closeable;

public abstract class SQLiteClosable implements Closeable {
    private int references = 1;

    protected abstract void onAllReferencesReleased();

    public synchronized void acquireReference() {
        if (references <= 0) throw new IllegalStateException("already closed");
        references++;
    }
    public void releaseReference() {
        synchronized (this) {
            if (--references != 0) return;
        }
        onAllReferencesReleased();
    }
    @Override public void close() { releaseReference(); }
}
