package android.net;

import android.os.Handler;
import android.os.Looper;
import java.net.NetworkInterface;
import java.net.SocketException;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;

/** Whether the computer has a network. Apps see it as a cable, which costs nothing to use. */
public class ConnectivityManager {
    public static final String CONNECTIVITY_ACTION = "android.net.conn.CONNECTIVITY_CHANGE";
    public static final int TYPE_MOBILE = 0;
    public static final int TYPE_WIFI = 1;
    public static final int TYPE_ETHERNET = 9;
    public static final int RESTRICT_BACKGROUND_STATUS_DISABLED = 1;

    public static class NetworkCallback {
        public static final int FLAG_NONE = 0;

        public NetworkCallback() { }
        public NetworkCallback(int flags) { }

        public void onAvailable(Network network) { }
        public void onUnavailable() { }
        public void onLosing(Network network, int millis) { }
        public void onLost(Network network) { }
        public void onCapabilitiesChanged(Network network, NetworkCapabilities capabilities) { }
        public void onBlockedStatusChanged(Network network, boolean blocked) { }
    }

    private final Set<NetworkCallback> listeners = Collections.synchronizedSet(new HashSet<>());

    ConnectivityManager() { }

    private static boolean connected() {
        try {
            for (NetworkInterface each : Collections.list(NetworkInterface.getNetworkInterfaces()))
                if (each.isUp() && !each.isLoopback() && each.getInetAddresses().hasMoreElements()) return true;
        } catch (SocketException unknown) {
            android.util.Log.w("DroidBridge", "cannot tell whether there is a network", unknown);
        }
        return false;
    }

    public Network getActiveNetwork() { return connected() ? new Network() : null; }
    public Network[] getAllNetworks() { return connected() ? new Network[] {new Network()} : new Network[0]; }
    public NetworkInfo getActiveNetworkInfo() { return connected() ? new NetworkInfo() : null; }
    public NetworkInfo getNetworkInfo(Network network) { return network == null ? null : getActiveNetworkInfo(); }
    public NetworkInfo getNetworkInfo(int type) { return type == TYPE_ETHERNET ? getActiveNetworkInfo() : null; }
    public NetworkInfo[] getAllNetworkInfo() { return connected() ? new NetworkInfo[] {new NetworkInfo()} : new NetworkInfo[0]; }
    public NetworkCapabilities getNetworkCapabilities(Network network) { return network != null && connected() ? new NetworkCapabilities() : null; }
    public boolean isActiveNetworkMetered() { return false; }
    public boolean isDefaultNetworkActive() { return connected(); }
    public int getRestrictBackgroundStatus() { return RESTRICT_BACKGROUND_STATUS_DISABLED; }
    public boolean bindProcessToNetwork(Network network) { return true; }
    public Network getBoundNetworkForProcess() { return null; }
    public ProxyInfo getDefaultProxy() { return null; }

    /** Says what is there now. Later changes are not told. */
    private void tell(NetworkCallback listener, Handler handler) {
        if (listener == null) throw new IllegalArgumentException("no network callback");
        if (!listeners.add(listener)) throw new IllegalArgumentException("this network callback is registered already");
        handler.post(() -> {
            Network network = getActiveNetwork();
            if (network == null || !listeners.contains(listener)) return;
            listener.onAvailable(network);
            listener.onCapabilitiesChanged(network, new NetworkCapabilities());
            listener.onBlockedStatusChanged(network, false);
        });
    }
    public void registerDefaultNetworkCallback(NetworkCallback listener) { tell(listener, new Handler(Looper.getMainLooper())); }
    public void registerDefaultNetworkCallback(NetworkCallback listener, Handler handler) { tell(listener, handler); }
    public void registerNetworkCallback(NetworkRequest request, NetworkCallback listener) { registerDefaultNetworkCallback(listener); }
    public void registerNetworkCallback(NetworkRequest request, NetworkCallback listener, Handler handler) { tell(listener, handler); }
    public void requestNetwork(NetworkRequest request, NetworkCallback listener) { registerDefaultNetworkCallback(listener); }
    public void unregisterNetworkCallback(NetworkCallback listener) {
        if (!listeners.remove(listener)) throw new IllegalArgumentException("NetworkCallback was not registered");
    }
}
