package android.os;

/** The probe supervisor owns the lifetime of the single guest process. */
public final class Process {
    private Process() {}

    public static int myPid() { return 1; }

    public static void killProcess(int pid) {
        if (pid != myPid()) throw new SecurityException("Not the guest process");
        System.err.println("Probe: guest requested exit during teardown");
    }
}
