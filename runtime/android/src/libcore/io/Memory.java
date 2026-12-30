package libcore.io;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Field;

/**
 * Reads and writes memory by its address. Android does not document this class, but Google's
 * protobuf, which is in many apps, takes a system without it for no Android at all.
 */
public final class Memory {
    private static final MethodHandle GET_BYTE, PUT_BYTE, GET_INT, PUT_INT, GET_LONG, PUT_LONG;
    static {
        try {
            Class<?> type = Class.forName("sun.misc.Unsafe");
            Field only = type.getDeclaredField("theUnsafe");
            only.setAccessible(true);
            Object unsafe = only.get(null);
            GET_BYTE = get(unsafe, "getByte", byte.class);
            PUT_BYTE = put(unsafe, "putByte", byte.class);
            GET_INT = get(unsafe, "getInt", int.class);
            PUT_INT = put(unsafe, "putInt", int.class);
            GET_LONG = get(unsafe, "getLong", long.class);
            PUT_LONG = put(unsafe, "putLong", long.class);
        } catch (ReflectiveOperationException missing) {
            throw new ExceptionInInitializerError(missing);
        }
    }

    private Memory() { }

    private static MethodHandle get(Object unsafe, String name, Class<?> type) throws ReflectiveOperationException {
        return MethodHandles.lookup().bind(unsafe, name, MethodType.methodType(type, long.class));
    }
    private static MethodHandle put(Object unsafe, String name, Class<?> type) throws ReflectiveOperationException {
        return MethodHandles.lookup().bind(unsafe, name, MethodType.methodType(void.class, long.class, type));
    }
    private static IllegalStateException never(Throwable failure) { return new IllegalStateException(failure); }

    public static byte peekByte(long address) {
        try {
            return (byte) GET_BYTE.invokeExact(address);
        } catch (Throwable failure) {
            throw never(failure);
        }
    }
    public static void pokeByte(long address, byte value) {
        try {
            PUT_BYTE.invokeExact(address, value);
        } catch (Throwable failure) {
            throw never(failure);
        }
    }
    public static int peekInt(long address, boolean swap) {
        try {
            int value = (int) GET_INT.invokeExact(address);
            return swap ? Integer.reverseBytes(value) : value;
        } catch (Throwable failure) {
            throw never(failure);
        }
    }
    public static void pokeInt(long address, int value, boolean swap) {
        try {
            PUT_INT.invokeExact(address, swap ? Integer.reverseBytes(value) : value);
        } catch (Throwable failure) {
            throw never(failure);
        }
    }
    public static long peekLong(long address, boolean swap) {
        try {
            long value = (long) GET_LONG.invokeExact(address);
            return swap ? Long.reverseBytes(value) : value;
        } catch (Throwable failure) {
            throw never(failure);
        }
    }
    public static void pokeLong(long address, long value, boolean swap) {
        try {
            PUT_LONG.invokeExact(address, swap ? Long.reverseBytes(value) : value);
        } catch (Throwable failure) {
            throw never(failure);
        }
    }

    public static void peekByteArray(long address, byte[] to, int at, int count) {
        check(to, at, count);
        for (int i = 0; i < count; i++) to[at + i] = peekByte(address + i);
    }
    public static void pokeByteArray(long address, byte[] from, int at, int count) {
        check(from, at, count);
        for (int i = 0; i < count; i++) pokeByte(address + i, from[at + i]);
    }
    private static void check(byte[] array, int at, int count) {
        if (at < 0 || count < 0 || count > array.length - at) throw new ArrayIndexOutOfBoundsException(at + " and " + count + " more of " + array.length);
    }
}
