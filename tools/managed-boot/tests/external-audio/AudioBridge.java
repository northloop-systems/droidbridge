package dev.ddb.external;
public final class AudioBridge {
    public static native int start(int seed);
    public static native int progress();
    public static native int stop();
}
