package android.os;

/** Type for local binding results. DDB does not provide Binder transactions. */
public interface IBinder {
    boolean isBinderAlive();
    boolean pingBinder();
}
