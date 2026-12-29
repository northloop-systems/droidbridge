package android.os;

/** What a Service would be reached by. No Service is ever bound. */
public interface IBinder {
    boolean isBinderAlive();
    boolean pingBinder();
}
