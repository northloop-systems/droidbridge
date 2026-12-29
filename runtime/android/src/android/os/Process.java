package android.os;

public final class Process {
    private static final int MY_PID = 1;

    private Process() { }

    public static int myPid() { return MY_PID; }

    /** The app ends with its window. Until then it has to go on. */
    public static void killProcess(int pid) {
        if (pid != MY_PID) throw new SecurityException("there are no other processes");
        System.err.println("DDB the app asked to be ended");
    }
}
