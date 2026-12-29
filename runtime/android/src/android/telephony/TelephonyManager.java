package android.telephony;

/** There is no phone, and this says so. */
public class TelephonyManager {
    public static final int PHONE_TYPE_NONE = 0;
    public static final int SIM_STATE_ABSENT = 1;
    public static final int NETWORK_TYPE_UNKNOWN = 0;

    public int getPhoneType() { return PHONE_TYPE_NONE; }
    public int getSimState() { return SIM_STATE_ABSENT; }
    public boolean hasIccCard() { return false; }
    public int getNetworkType() { return NETWORK_TYPE_UNKNOWN; }
    public int getDataNetworkType() { return NETWORK_TYPE_UNKNOWN; }
    public boolean isNetworkRoaming() { return false; }
    public boolean isVoiceCapable() { return false; }
    public boolean isSmsCapable() { return false; }
    public String getSimCountryIso() { return ""; }
    public String getSimOperator() { return ""; }
    public String getSimOperatorName() { return ""; }
    public String getNetworkCountryIso() { return ""; }
    public String getNetworkOperator() { return ""; }
    public String getNetworkOperatorName() { return ""; }
}
