package ddb.runtime;

import java.lang.invoke.MethodType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.nio.Buffer;
import java.nio.ByteBuffer;

/** The bridge to the app's ARM64 side, which is another program. runtime/calls has the rest. */
final class Calls {
    private static ClassLoader app;

    private Calls() { }

    /** If this is the bridge that the app uses. */
    static boolean isUsed() { return app != null; }

    /** Before any class of the app runs, and once. The current thread becomes the main one there too. */
    static void start(ClassLoader loader, String library) {
        if (app != null) throw new IllegalStateException("the app's ARM64 side was started already");
        app = loader;
        System.load(library);
        start();
    }

    private static native void start();
    /** Loads a library and lets it get ready. Returns why it could not be loaded, or null. */
    static native String load(String path);
    /** Where the first of these symbols is that a library has, or 0. Each has a zero after it. */
    static native long address(String names);
    /** Lets a native method call what is there. */
    static native boolean bind(Class<?> owner, String name, String shape, long address);
    /** The memory that both sides see. */
    static native ByteBuffer memory();
    /** A buffer of its own with a part of it, or null. */
    static native ByteBuffer part(long place, int size);
    /** Where a buffer starts in it, or -1 if it is somewhere else. */
    static native long place(Buffer buffer);
    /**
     * Calls a function that knows nothing of Java. The kinds are letters as in JNI, and P for a place
     * in the memory that both sides see.
     */
    static native long c(long function, String kinds, long[] values);
    /** As above, for a function that gives text, or null. */
    static native String text(long function, String kinds, long[] values);

    /** For FindClass. The app's side calls this and the next one. */
    private static Class<?> find(String name) {
        try {
            return Class.forName(name.replace('/', '.'), false, app);
        } catch (ClassNotFoundException missing) {
            NoClassDefFoundError error = new NoClassDefFoundError(name);
            error.initCause(missing);
            throw error;
        }
    }
    /** Before the engine makes a frame. */
    private static void frame() { Patch.beforeFrame(); }
    /** For FromReflectedMethod. */
    private static String signature(Object executable) {
        MethodType type = executable instanceof Method
                ? MethodType.methodType(((Method) executable).getReturnType(), ((Method) executable).getParameterTypes())
                : MethodType.methodType(void.class, ((Constructor<?>) executable).getParameterTypes());
        return type.toMethodDescriptorString();
    }
}
