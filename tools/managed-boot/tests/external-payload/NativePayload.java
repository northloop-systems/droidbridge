package dev.ddb.external;

public final class NativePayload {
    public native void stringValue(String value);
    public native void compound(int value, String witness, long wide);
    public native void ints(int low, int high);
    public native void longs(long low, long high);
    public native void pairFlag(long first, long second, boolean flag);
    public native void objectArg(Object value);
    public native long read();
    public native long advance(long value);
}
