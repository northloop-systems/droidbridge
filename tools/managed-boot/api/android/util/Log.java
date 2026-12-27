package android.util;

import java.nio.charset.StandardCharsets;
import java.util.Objects;

/** Small local managed diagnostics sink; no logcat, host lookup, or external transport. */
public final class Log {
    public static final int VERBOSE=2, DEBUG=3, INFO=4, WARN=5, ERROR=6, ASSERT=7;
    private static final int MAX_TAG=64, MAX_MESSAGE=1024, MAX_RECORDS=128;
    private static int emitted;
    private Log() { }

    public static synchronized boolean isLoggable(String tag, int level) {
        return emitted < MAX_RECORDS && level >= INFO && level <= ASSERT && (tag == null || tag.length() <= MAX_TAG);
    }

    public static int v(String tag,String message) { return println(VERBOSE,tag,message); }
    public static int d(String tag,String message) { return println(DEBUG,tag,message); }
    public static int i(String tag,String message) { return println(INFO,tag,message); }
    public static int w(String tag,String message) { return println(WARN,tag,message); }
    public static int e(String tag,String message) { return println(ERROR,tag,message); }
    public static int wtf(String tag,String message) { return println(ASSERT,tag,message); }
    public static int v(String tag,String message,Throwable t) { return withThrowable(VERBOSE,tag,message,t); }
    public static int d(String tag,String message,Throwable t) { return withThrowable(DEBUG,tag,message,t); }
    public static int i(String tag,String message,Throwable t) { return withThrowable(INFO,tag,message,t); }
    public static int w(String tag,String message,Throwable t) { return withThrowable(WARN,tag,message,t); }
    public static int e(String tag,String message,Throwable t) { return withThrowable(ERROR,tag,message,t); }
    public static int wtf(String tag,String message,Throwable t) { return withThrowable(ASSERT,tag,message,t); }
    public static int w(String tag,Throwable t) { return withThrowable(WARN,tag,"",t); }
    public static int wtf(String tag,Throwable t) { return withThrowable(ASSERT,tag,"",t); }

    private static int withThrowable(int level,String tag,String message,Throwable t) {
        Objects.requireNonNull(message,"log message");
        if (message.length() > MAX_MESSAGE) return 0;
        // No implicit Throwable message, stack, class name, or host path access.
        return println(level,tag,t == null ? message : message + " [exception details omitted]");
    }

    public static synchronized int println(int priority,String tag,String message) {
        Objects.requireNonNull(message,"log message");
        if (priority < VERBOSE || priority > ASSERT) throw new IllegalArgumentException("unknown log priority");
        if (!isLoggable(tag,priority) || message.length() > MAX_MESSAGE) return 0;
        String line="DDB app log " + severity(priority) + " [" + escape(tag == null ? "<null>" : tag) + "] " + escape(message);
        emitted++;
        System.err.println(line);
        return line.getBytes(StandardCharsets.UTF_8).length + 1;
    }

    private static String severity(int priority) {
        switch (priority) {
            case INFO: return "I";
            case WARN: return "W";
            case ERROR: return "E";
            case ASSERT: return "A";
            default: throw new IllegalArgumentException("filtered priority");
        }
    }

    private static String escape(String value) {
        StringBuilder result=new StringBuilder(value.length());
        for (int i=0;i<value.length();i++) {
            char c=value.charAt(i);
            if (c=='\\') result.append("\\\\");
            else if (c=='\n') result.append("\\n");
            else if (c=='\r') result.append("\\r");
            else if (c=='\t') result.append("\\t");
            else if (Character.isISOControl(c) || Character.isSurrogate(c) || Character.getType(c)==Character.FORMAT || c=='\u2028' || c=='\u2029') {
                result.append("\\u");
                for (int shift=12;shift>=0;shift-=4) result.append(Character.forDigit((c>>>shift)&15,16));
            } else result.append(c);
        }
        return result.toString();
    }
}
