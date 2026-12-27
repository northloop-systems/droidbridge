package android.content;

/** Component factory and local callback contract. No system broadcast dispatch. */
public abstract class BroadcastReceiver {
    public abstract void onReceive(Context context, Intent intent);
}
