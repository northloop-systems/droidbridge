package dev.ddb.external;

public final class NativeState {
    public native long read();
    public native long advance(long input);
    public native boolean toggle(boolean input);
    public native void reset();
}
