package android.content;

/** Hears what the app itself broadcasts. Nothing comes from outside. */
public abstract class BroadcastReceiver {
    public abstract void onReceive(Context context, Intent intent);
}
