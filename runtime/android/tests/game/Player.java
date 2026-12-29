package game;

/** A class of an app with native methods, which nothing ever calls. */
public final class Player {
    public native void first();
    public static native int second(int value);
    public native void take(Player other);
    public void notNative() { }

    private Player() { }
}
