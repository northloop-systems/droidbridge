package android.content;

/** A dynamically registered local receiver; no ordered/sticky or remote broadcast machinery. */
public abstract class BroadcastReceiver {
    public BroadcastReceiver() { }
    public abstract void onReceive(Context context, Intent intent);
}
