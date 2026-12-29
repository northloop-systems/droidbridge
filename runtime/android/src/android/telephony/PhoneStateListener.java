package android.telephony;

/** Never called, as there is no phone. */
public class PhoneStateListener {
    public static final int LISTEN_NONE = 0;
    public static final int LISTEN_CALL_STATE = 32;

    public void onCallStateChanged(int state, String phoneNumber) { }
}
