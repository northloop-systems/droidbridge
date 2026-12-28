package android.os;

/**
 * Public application tracing API, with no tracing backend in this runtime.
 * Disabled tracing does not retain names, track nesting, or publish counters.
 */
public final class Trace {
    private Trace() { }

    public static boolean isEnabled() { return false; }

    // Android checks whether tracing is enabled before performing name
    // validation or writing an event. With tracing disabled these operations
    // intentionally do not even inspect their arguments.
    public static void beginSection(String sectionName) { }
    public static void endSection() { }
    public static void beginAsyncSection(String methodName, int cookie) { }
    public static void endAsyncSection(String methodName, int cookie) { }
    public static void setCounter(String counterName, long counterValue) { }
}
