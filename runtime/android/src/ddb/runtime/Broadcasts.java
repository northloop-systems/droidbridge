package ddb.runtime;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Handler;
import android.os.Looper;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/** Passes on what an app tells itself. */
public final class Broadcasts {
    private static final class Listener {
        final Context context;
        final BroadcastReceiver receiver;
        final IntentFilter filter;
        final Handler handler;

        Listener(Context context, BroadcastReceiver receiver, IntentFilter filter, Handler handler) {
            this.context = context;
            this.receiver = receiver;
            this.filter = filter;
            this.handler = handler;
        }
    }

    private static final List<Listener> LISTENERS = new CopyOnWriteArrayList<>();

    private Broadcasts() { }

    /** Without a receiver, an app only asks what was said last, which is nothing. */
    public static void listen(Context context, BroadcastReceiver receiver, IntentFilter filter, Handler handler) {
        if (receiver == null) return;
        LISTENERS.add(new Listener(context, receiver, new IntentFilter(filter), handler != null ? handler : new Handler(Looper.getMainLooper())));
    }

    public static void stop(BroadcastReceiver receiver) {
        if (!LISTENERS.removeIf(each -> each.receiver == receiver))
            throw new IllegalArgumentException("Receiver not registered: " + receiver);
    }

    public static void send(Intent intent) {
        for (Listener each : LISTENERS)
            if (each.filter.ddbMatches(intent)) each.handler.post(() -> {
                if (LISTENERS.contains(each)) each.receiver.onReceive(each.context, new Intent(intent));
            });
    }
}
