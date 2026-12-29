package android.net;

import android.os.Handler;
import android.os.Looper;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class ConnectivityManagerTest {
    /** Whether this computer has a network or not, the answers go together. */
    static void itsAnswersAgree() {
        ConnectivityManager manager = new ConnectivityManager();
        boolean online = manager.getActiveNetwork() != null;
        Check.equal(List.of(online, online, online, online ? 1 : 0, online ? 1 : 0), List.of(manager.getActiveNetworkInfo() != null, manager.isDefaultNetworkActive(),
                manager.getNetworkInfo(ConnectivityManager.TYPE_ETHERNET) != null, manager.getAllNetworks().length, manager.getAllNetworkInfo().length));
        Check.equal(null, manager.getNetworkInfo(ConnectivityManager.TYPE_MOBILE));
        Check.equal(null, manager.getNetworkCapabilities(null));
        Check.that(!manager.isActiveNetworkMetered(), "it costs nothing");
    }
    static void tellsOnceWhatThereIs() {
        TestApp.start();
        ConnectivityManager manager = new ConnectivityManager();
        List<String> heard = new ArrayList<>();
        ConnectivityManager.NetworkCallback listener = new ConnectivityManager.NetworkCallback() {
            @Override public void onAvailable(Network network) { heard.add("available"); }
            @Override public void onCapabilitiesChanged(Network network, NetworkCapabilities capabilities) { heard.add("capabilities"); }
        };
        ConnectivityManager.NetworkCallback stopped = new ConnectivityManager.NetworkCallback() {
            @Override public void onAvailable(Network network) { heard.add("never"); }
        };
        manager.registerDefaultNetworkCallback(listener);
        manager.registerNetworkCallback(null, stopped);
        Check.fails(IllegalArgumentException.class, "registered already", () -> manager.registerDefaultNetworkCallback(listener));
        Check.fails(IllegalArgumentException.class, "no network callback", () -> manager.registerDefaultNetworkCallback(null));
        manager.unregisterNetworkCallback(stopped);
        Check.fails(IllegalArgumentException.class, "not registered", () -> manager.unregisterNetworkCallback(stopped));
        boolean[] done = {false};
        new Handler(Looper.getMainLooper()).post(() -> done[0] = true);
        Looper.ddbLoopUntil(() -> done[0]);
        Check.equal(manager.getActiveNetwork() == null ? List.of() : List.of("available", "capabilities"), heard);
    }
}
