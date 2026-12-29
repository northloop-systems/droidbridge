package android.net;

/** The older way to say what kind of network there is. */
public class NetworkInfo {
    public enum State { CONNECTING, CONNECTED, SUSPENDED, DISCONNECTING, DISCONNECTED, UNKNOWN }
    public enum DetailedState {
        IDLE, SCANNING, CONNECTING, AUTHENTICATING, OBTAINING_IPADDR, CONNECTED, SUSPENDED,
        DISCONNECTING, DISCONNECTED, FAILED, BLOCKED, VERIFYING_POOR_LINK, CAPTIVE_PORTAL_CHECK
    }

    NetworkInfo() { }

    public int getType() { return ConnectivityManager.TYPE_ETHERNET; }
    public String getTypeName() { return "Ethernet"; }
    public int getSubtype() { return 0; }
    public String getSubtypeName() { return ""; }
    public boolean isConnected() { return true; }
    public boolean isConnectedOrConnecting() { return true; }
    public boolean isAvailable() { return true; }
    public boolean isRoaming() { return false; }
    public boolean isFailover() { return false; }
    public State getState() { return State.CONNECTED; }
    public DetailedState getDetailedState() { return DetailedState.CONNECTED; }
    public String getReason() { return null; }
    public String getExtraInfo() { return null; }
}
