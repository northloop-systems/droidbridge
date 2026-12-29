package android.os;

/** The computer looks after its power itself. */
public final class PowerManager {
    public static final int PARTIAL_WAKE_LOCK = 1;
    public static final int THERMAL_STATUS_NONE = 0;

    /** Only keeps count, as apps check that. */
    public static final class WakeLock {
        private boolean counted = true;
        private int held;

        WakeLock() { }

        public synchronized void acquire() { held = counted ? held + 1 : 1; }
        public void acquire(long millis) { acquire(); }
        public void release() { release(0); }
        public synchronized void release(int flags) {
            if (held == 0 && counted) throw new RuntimeException("WakeLock under-locked");
            if (held > 0) held--;
        }
        public synchronized boolean isHeld() { return held > 0; }
        public synchronized void setReferenceCounted(boolean value) { counted = value; }
    }

    PowerManager() { }

    public WakeLock newWakeLock(int kind, String tag) { return new WakeLock(); }
    public boolean isWakeLockLevelSupported(int kind) { return kind == PARTIAL_WAKE_LOCK; }
    public boolean isInteractive() { return true; }
    public boolean isScreenOn() { return true; }
    public boolean isPowerSaveMode() { return false; }
    public boolean isDeviceIdleMode() { return false; }
    public boolean isIgnoringBatteryOptimizations(String app) { return true; }
    public int getCurrentThermalStatus() { return THERMAL_STATUS_NONE; }
}
