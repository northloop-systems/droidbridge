package android.util;

/**
 * Says nothing, and tells apps so: what they write may be private. With the property
 * {@code ddb.log}, which is for finding out what an app misses, it goes to DroidBridge's log.
 */
public final class Log {
    public static final int VERBOSE = 2;
    public static final int DEBUG = 3;
    public static final int INFO = 4;
    public static final int WARN = 5;
    public static final int ERROR = 6;
    public static final int ASSERT = 7;

    private static final boolean SHOWN = Boolean.getBoolean("ddb.log");
    private static final String LETTERS = "??VDIWEA";

    private Log() { }

    public static boolean isLoggable(String tag, int level) { return SHOWN && level >= INFO; }
    public static int v(String tag, String message) { return write(VERBOSE, tag, message, null); }
    public static int v(String tag, String message, Throwable error) { return write(VERBOSE, tag, message, error); }
    public static int d(String tag, String message) { return write(DEBUG, tag, message, null); }
    public static int d(String tag, String message, Throwable error) { return write(DEBUG, tag, message, error); }
    public static int i(String tag, String message) { return write(INFO, tag, message, null); }
    public static int i(String tag, String message, Throwable error) { return write(INFO, tag, message, error); }
    public static int w(String tag, String message) { return write(WARN, tag, message, null); }
    public static int w(String tag, Throwable error) { return write(WARN, tag, "", error); }
    public static int w(String tag, String message, Throwable error) { return write(WARN, tag, message, error); }
    public static int e(String tag, String message) { return write(ERROR, tag, message, null); }
    public static int e(String tag, String message, Throwable error) { return write(ERROR, tag, message, error); }
    public static int wtf(String tag, String message) { return write(ASSERT, tag, message, null); }
    public static int wtf(String tag, Throwable error) { return write(ASSERT, tag, "", error); }
    public static int wtf(String tag, String message, Throwable error) { return write(ASSERT, tag, message, error); }
    public static int println(int level, String tag, String message) { return write(level, tag, message, null); }

    public static String getStackTraceString(Throwable error) {
        if (error == null) return "";
        java.io.StringWriter text = new java.io.StringWriter();
        error.printStackTrace(new java.io.PrintWriter(text, true));
        return text.toString();
    }

    private static synchronized int write(int level, String tag, String message, Throwable error) {
        if (!SHOWN) return 0;
        String line = LETTERS.charAt(Math.max(0, Math.min(level, ASSERT))) + " " + tag + ": " + message + " " + getStackTraceString(error);
        System.err.println(line);
        return line.length();
    }
}
