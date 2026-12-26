package dev.ddb.external;
public final class MultiStringBridge {
    public native void triple(long a, long b, long c, String value);
    public native void pair(long a, long b, String value);
    public native void dual(int tag, String first, String second, long wide);
    public native long read();
    public native long advance(long value);
}
