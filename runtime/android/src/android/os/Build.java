package android.os;

public final class Build {
    public static final String MANUFACTURER = "DroidBridge";
    public static final String MODEL = "DroidBridge";
    public static final String[] SUPPORTED_ABIS = {"arm64-v8a"};

    public static final class VERSION {
        public static final int SDK_INT = 35;
        public static final String RELEASE = "15";
        public static final String CODENAME = "REL";

        private VERSION() { }
    }

    private Build() { }
}
