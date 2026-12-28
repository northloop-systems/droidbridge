package dev.ddb.external;
public final class StringBridge {
    public static native boolean matchesExpected(String value);
    public static native String createUtf16();
    public static native String createModifiedUtf8();
    public static native String transfer(String value);
    public static native long state();
    public static native long color(long input);
}
