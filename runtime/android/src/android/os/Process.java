package android.os;

public final class Process {
    public static final int FIRST_APPLICATION_UID = 10000;
    private static final int MY_PID = 1;

    private static final long STARTED = SystemClock.uptimeMillis();

    private static volatile String name = "";

    private Process() { }

    public static String myProcessName() { return name; }
    public static void ddbSetName(String app) { name = app; }

    public static long getStartUptimeMillis() { return STARTED; }
    public static long getStartElapsedRealtime() { return STARTED; }
    public static boolean is64Bit() { return true; }

    public static int myPid() { return MY_PID; }
    @SuppressWarnings("deprecation") // Android has no other name for it.
    public static int myTid() { return (int) Thread.currentThread().getId(); }
    public static int myUid() { return FIRST_APPLICATION_UID; }
    /** The computer decides that itself. */
    public static void setThreadPriority(int priority) { }
    public static void setThreadPriority(int thread, int priority) { }

    /** The app ends with its window. Until then it has to go on. */
    public static void killProcess(int pid) {
        if (pid != MY_PID) throw new SecurityException("there are no other processes");
        System.err.println("DDB the app asked to be ended");
    }
}
