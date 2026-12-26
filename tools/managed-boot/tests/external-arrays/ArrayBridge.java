package dev.ddb.external;
public final class ArrayBridge {
    public static native void mutateBytes(byte[] value);
    public static native void mutateInts(int[] value);
    public static native byte[] newBytes();
    public static native int[] newInts();
    public static native byte[] aliasBytes(byte[] value);
    public static native int[] aliasInts(int[] value);
    public static native long state();
    public static native long color(long value);
}
