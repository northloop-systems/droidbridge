package game;

import android.content.Context;
import android.content.res.AssetManager;
import android.view.Surface;
import java.lang.reflect.Method;

/** One native method for each shape that the bridge knows, in the order of its list. */
public class Natives {
    static native void a00();
    native int a01();
    static native long a02();
    native boolean a03();
    static native void a04(int a);
    native int a05(int a);
    static native long a06(int a);
    native boolean a07(int a);
    static native void a08(long a);
    native int a09(long a);
    static native long a10(long a);
    native boolean a11(long a);
    static native void a12(boolean a);
    native int a13(boolean a);
    static native long a14(boolean a);
    native boolean a15(boolean a);
    static native void a16(String a);
    native void a17(int a, String b, long c);
    static native void a18(int a, int b);
    native void a19(long a, long b);
    static native void a20(long a, long b, boolean c);
    native void a21(Object a);
    static native int a22(Surface a);
    native void a23(byte[] a);
    static native void a24(int[] a);
    native byte[] a25();
    static native int[] a26();
    native byte[] a27(byte[] a);
    static native int[] a28(int[] a);
    native int a29(AssetManager a);
    static native String a30();
    native String a31(String a);
    static native void a32(long a, long b, long c, String d);
    native void a33(long a, long b, String c);
    static native void a34(int a, String b, String c, long d);
    native void a35(Context a);
    static native void a36(Surface a);
    native void a37(int a, Surface b);
    static native boolean a38(int a, Surface b);
    native boolean a39(String a);
    static native void a40(int a, int b, int c, int d);
    native void a41(long a, long b, long c, long d);
    static native Object a42(long a, Class<?> b, Method c, Object[] d);
    native void a43(AssetManager a);
    static native void a44(Token a);
    native boolean a45(Other a);
}
