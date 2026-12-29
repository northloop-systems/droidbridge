package android.os;

/** What this is. It does not pretend to be a phone of somebody. */
public class Build {
    public static final String UNKNOWN = "unknown";
    private static final String NAME = "DroidBridge";
    private static final String CODE_NAME = "droidbridge";

    public static final String MANUFACTURER = NAME;
    public static final String BRAND = NAME;
    public static final String MODEL = NAME;
    public static final String DEVICE = CODE_NAME;
    public static final String PRODUCT = CODE_NAME;
    public static final String BOARD = CODE_NAME;
    public static final String HARDWARE = CODE_NAME;
    public static final String SOC_MANUFACTURER = UNKNOWN;
    public static final String SOC_MODEL = UNKNOWN;
    public static final String BOOTLOADER = UNKNOWN;
    public static final String RADIO = UNKNOWN;
    public static final String SERIAL = UNKNOWN;
    public static final String SKU = UNKNOWN;
    public static final String ODM_SKU = UNKNOWN;
    public static final String HOST = UNKNOWN;
    public static final String USER = UNKNOWN;
    public static final String ID = CODE_NAME;
    public static final String DISPLAY = CODE_NAME;
    public static final String TYPE = "user";
    public static final String TAGS = CODE_NAME;
    public static final String FINGERPRINT = CODE_NAME;

    public static final String[] SUPPORTED_ABIS = {"arm64-v8a"};
    public static final String[] SUPPORTED_64_BIT_ABIS = {"arm64-v8a"};
    public static final String[] SUPPORTED_32_BIT_ABIS = {};
    public static final String CPU_ABI = "arm64-v8a";
    public static final String CPU_ABI2 = "";

    public static class VERSION {
        public static final int SDK_INT = 35;
        public static final String SDK = "35";
        public static final String RELEASE = "15";
        public static final String RELEASE_OR_CODENAME = RELEASE;
        public static final String RELEASE_OR_PREVIEW_DISPLAY = RELEASE;
        public static final String CODENAME = "REL";
        public static final String INCREMENTAL = CODE_NAME;
        public static final String BASE_OS = "";
        public static final String SECURITY_PATCH = "";
    }

    public static String getRadioVersion() { return null; }
}
