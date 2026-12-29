package android.os;

/** Checks that developers turn on for themselves. They stay off here. */
public final class StrictMode {
    private static volatile ThreadPolicy thread = ThreadPolicy.LAX;
    private static volatile VmPolicy process = VmPolicy.LAX;

    private StrictMode() { }

    public static final class ThreadPolicy {
        public static final ThreadPolicy LAX = new ThreadPolicy();
        private ThreadPolicy() { }

        public static final class Builder {
            public Builder() { }
            public Builder(ThreadPolicy like) { }
            public Builder detectAll() { return this; }
            public Builder permitAll() { return this; }
            public Builder detectNetwork() { return this; }
            public Builder permitNetwork() { return this; }
            public Builder detectDiskReads() { return this; }
            public Builder permitDiskReads() { return this; }
            public Builder detectDiskWrites() { return this; }
            public Builder permitDiskWrites() { return this; }
            public Builder detectCustomSlowCalls() { return this; }
            public Builder permitCustomSlowCalls() { return this; }
            public Builder detectResourceMismatches() { return this; }
            public Builder permitResourceMismatches() { return this; }
            public Builder detectUnbufferedIo() { return this; }
            public Builder permitUnbufferedIo() { return this; }
            public Builder penaltyLog() { return this; }
            public Builder penaltyDialog() { return this; }
            public Builder penaltyDeath() { return this; }
            public Builder penaltyDeathOnNetwork() { return this; }
            public Builder penaltyFlashScreen() { return this; }
            public Builder penaltyDropBox() { return this; }
            public ThreadPolicy build() { return new ThreadPolicy(); }
        }
    }

    public static final class VmPolicy {
        public static final VmPolicy LAX = new VmPolicy();
        private VmPolicy() { }

        public static final class Builder {
            public Builder() { }
            public Builder(VmPolicy like) { }
            public Builder detectAll() { return this; }
            public Builder detectActivityLeaks() { return this; }
            public Builder detectLeakedClosableObjects() { return this; }
            public Builder detectLeakedSqlLiteObjects() { return this; }
            public Builder detectLeakedRegistrationObjects() { return this; }
            public Builder detectFileUriExposure() { return this; }
            public Builder penaltyLog() { return this; }
            public Builder penaltyDeath() { return this; }
            public Builder penaltyDropBox() { return this; }
            public VmPolicy build() { return new VmPolicy(); }
        }
    }

    public static ThreadPolicy getThreadPolicy() { return thread; }
    public static void setThreadPolicy(ThreadPolicy policy) { thread = policy; }
    public static VmPolicy getVmPolicy() { return process; }
    public static void setVmPolicy(VmPolicy policy) { process = policy; }
    public static void enableDefaults() { }
    public static ThreadPolicy allowThreadDiskReads() { return thread; }
    public static ThreadPolicy allowThreadDiskWrites() { return thread; }
    public static void noteSlowCall(String name) { }
}
