package android.net;

/** What the computer's network can do. */
public final class NetworkCapabilities {
    public static final int TRANSPORT_CELLULAR = 0;
    public static final int TRANSPORT_WIFI = 1;
    public static final int TRANSPORT_ETHERNET = 3;
    public static final int NET_CAPABILITY_NOT_METERED = 11;
    public static final int NET_CAPABILITY_INTERNET = 12;
    public static final int NET_CAPABILITY_NOT_RESTRICTED = 13;
    public static final int NET_CAPABILITY_TRUSTED = 14;
    public static final int NET_CAPABILITY_NOT_VPN = 15;
    public static final int NET_CAPABILITY_VALIDATED = 16;
    public static final int NET_CAPABILITY_NOT_ROAMING = 18;
    public static final int NET_CAPABILITY_FOREGROUND = 19;
    public static final int NET_CAPABILITY_NOT_CONGESTED = 20;
    public static final int NET_CAPABILITY_NOT_SUSPENDED = 21;

    public boolean hasTransport(int kind) { return kind == TRANSPORT_ETHERNET; }
    public boolean hasCapability(int kind) {
        switch (kind) {
            case NET_CAPABILITY_NOT_METERED:
            case NET_CAPABILITY_INTERNET:
            case NET_CAPABILITY_NOT_RESTRICTED:
            case NET_CAPABILITY_TRUSTED:
            case NET_CAPABILITY_NOT_VPN:
            case NET_CAPABILITY_VALIDATED:
            case NET_CAPABILITY_NOT_ROAMING:
            case NET_CAPABILITY_FOREGROUND:
            case NET_CAPABILITY_NOT_CONGESTED:
            case NET_CAPABILITY_NOT_SUSPENDED: return true;
            default: return false;
        }
    }
    /** Zero says that nobody knows. */
    public int getLinkDownstreamBandwidthKbps() { return 0; }
    public int getLinkUpstreamBandwidthKbps() { return 0; }
}
