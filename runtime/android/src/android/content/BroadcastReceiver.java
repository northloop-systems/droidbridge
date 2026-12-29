package android.content;

/** Never called, as nothing is broadcast. */
public abstract class BroadcastReceiver {
    public abstract void onReceive(Context context, Intent intent);
}
