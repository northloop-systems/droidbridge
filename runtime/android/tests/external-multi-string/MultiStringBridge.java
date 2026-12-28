package dev.ddb.external;
public final class MultiStringBridge {
    public static native Object invoke(long key, Class<?> type, java.lang.reflect.Method method, Object[] arguments);
    public native void fourInt(int a, int b, int c, int d);
    public static native void fourLong(long a, long b, long c, long d);
    public native void triple(long a, long b, long c, String value);
    public native void pair(long a, long b, String value);
    public native void dual(int tag, String first, String second, long wide);
    public native long read();
    public native long advance(long value);
}
