package app;

import java.nio.ByteBuffer;

/** Methods of the pretend app's library. */
public class Natives {
    public static ByteBuffer memory;

    // Values
    static native boolean not(boolean value);
    static native byte addByte(byte a, byte b);
    static native char nextChar(char value);
    static native short addShort(short a, short b);
    static native int addInt(int a, int b);
    static native long addLong(long a, long b);
    static native float halfFloat(float value);
    static native double halfDouble(double value);
    static native String all(boolean z, byte b, char c, short s, int i, long j, float f, double d, String l,
            int i2, float f2, long j2, double d2, short s2, float f3, double d3, float f4, double d4, float f5, byte b2, double d5, float f6, int i3);
    native Object self();
    static native Class<?> own();

    // Calls of Java
    static native String callEach(Target target, Object sub);
    static native String fields(Target target);
    static native Object make(int number, String text, double fraction);
    static native int depth(int left);
    static native void failing(String message);
    static native String caught(Target target);
    static native void loads(String how, String what, Object reflected);
    static native int reflected(Object method, Object constructor, Object field, Target target);

    // Strings and arrays
    static native String copy(String text);
    static native String copyUtf(String text);
    static native int lengthUtf(String text);
    static native String part(String text, int start, int count, boolean utf);
    static native void twice(boolean[] z, byte[] b, char[] c, short[] s, int[] i, long[] j, float[] f, double[] d);
    static native void onlyLooks(int[] values, int mode);
    static native int[] region(int[] values, int start, int count);
    static native void setRegion(byte[] values, int start, int count);
    static native Object[] objects(Object first, int count);

    // The rest
    static native String missingClass(String name);
    static native ByteBuffer give(int size);
    static native int sum(ByteBuffer buffer);
    static native void fill(int value);
    static native void release();
    static native boolean threads(int count, Target target);
    static native int registered(int value);
    static native int registeredTwice(int value);
    static native int version();
    static native boolean references(Object object);
    static native long nothing(long value);
    static native void bytes(byte[] values);
}
