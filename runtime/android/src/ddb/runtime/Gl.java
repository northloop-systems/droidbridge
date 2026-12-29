package ddb.runtime;

import android.opengl.EGLObjectHandle;
import android.view.Surface;
import android.view.SurfaceHolder;
import java.lang.reflect.Array;
import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.DoubleBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.nio.LongBuffer;
import java.nio.ShortBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * OpenGL and EGL for Java, which are the same as for the app's ARM64 side, so both can draw together.
 * The build gives each of Android's methods code that calls this. The methods are named as in C, and
 * only differ in this: an array comes with where to start in it, handles are objects, and flags are
 * boolean.
 */
public final class Gl {
    private static final String[] LIBRARIES = {"libEGL.so", "libGLESv2.so"};
    private static final int TEXT_END = 1;
    private static final Map<String, Long> FUNCTIONS = new ConcurrentHashMap<>();
    /** What OpenGL reads later, for each attribute of a vertex. */
    private static final Map<Object, Buffer> KEPT = new ConcurrentHashMap<>();
    private static final ThreadLocal<Room> ROOM = ThreadLocal.withInitial(Room::new);
    private static boolean open;

    /** Memory for what only matters during a call. */
    private static final class Room {
        private ByteBuffer memory = SharedMemory.allocateDirect(1 << 16).order(ByteOrder.nativeOrder());
        private int used;

        /** The place of a new part, from which the position of the memory starts. */
        int take(int size) {
            int from = used + 7 & ~7;
            if (size > memory.capacity() - from) {
                // The parts before stay where they are, as somebody still has the buffer.
                memory = SharedMemory.allocateDirect(Math.addExact(size, 1 << 16)).order(ByteOrder.nativeOrder());
                from = 0;
            }
            used = from + size;
            return from;
        }
    }

    private static final class Lent {
        final Map<Object, Long> arrays = new IdentityHashMap<>();
        final List<Runnable> after = new ArrayList<>();
    }

    private Gl() { }

    /** C takes several pieces of text, each by its address and length. */
    public static void shaderSource(int shader, byte[] text) {
        ByteBuffer memory = SharedMemory.allocateDirect(Math.addExact(text.length, 16)).order(ByteOrder.nativeOrder());
        // This gives its first argument back, which is the address of the text for the app's side.
        long address = Calls.c(library("memmove"), "PPJ", new long[] {Calls.place(memory) + 16, Calls.place(memory) + 16, 0});
        memory.putLong(0, address).putInt(8, text.length);
        for (int i = 0; i < text.length; i++) memory.put(16 + i, text[i]);
        call("glShaderSource", "(IILjava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)V", new Object[] {shader, 1, memory, part(memory, 8, 4)});
    }

    /** Calls the function of C with this name. {@code type} is that of Android's method. */
    public static Object call(String name, String type, Object[] given) {
        long function = library(name);
        String result = type.substring(type.indexOf(')') + 1);
        if (function == 0) return none(result);
        StringBuilder kinds = new StringBuilder();
        long[] values = new long[given.length];
        Room room = ROOM.get();
        room.used = 0;
        Lent lent = new Lent();
        for (int i = 0; i < given.length; i++) {
            Object value = given[i];
            int number = kinds.length();
            if (value == null) {
                kinds.append('J');
                // Its start does not matter then.
                if (isArray(type, i)) i++;
            } else if (value.getClass().isArray()) {
                kinds.append('P');
                values[number] = lend(room, value, (Integer) given[++i], lent);
            } else if (value instanceof Buffer) {
                kinds.append('P');
                boolean stays = name.startsWith("glVertexAttrib") && name.endsWith("Pointer");
                values[number] = lend(room, (Buffer) value, stays ? given[0] : null, lent);
            } else if (value instanceof String) {
                byte[] text = ((String) value).getBytes(StandardCharsets.UTF_8);
                byte[] ended = java.util.Arrays.copyOf(text, text.length + TEXT_END);
                kinds.append('P');
                values[number] = lend(room, ended, 0, lent);
            } else if (value instanceof Float) {
                kinds.append('F');
                values[number] = Integer.toUnsignedLong(Float.floatToRawIntBits((Float) value));
            } else {
                kinds.append('J');
                values[number] = number(value);
            }
        }
        if (result.equals("Ljava/lang/String;")) return Calls.text(function, kinds.toString(), values);
        long got = Calls.c(function, kinds.toString(), values);
        lent.after.forEach(Runnable::run);
        return object(result, got);
    }

    private static long library(String name) { return FUNCTIONS.computeIfAbsent(name, Gl::find); }
    private static long find(String name) {
        synchronized (Gl.class) {
            if (!open) {
                for (String library : LIBRARIES) Libraries.load(library);
                open = true;
            }
        }
        long found = Calls.address(name + "\0");
        if (found == 0) Missing.used(name);
        return found;
    }

    private static boolean windows;
    /** Before the first Surface is asked for its window. */
    public static synchronized void prepareWindows() {
        if (windows) return;
        Libraries.load("libandroid.so");
        windows = Calls.bind(Surface.class, "window", "()J", Calls.address("ANativeWindow_fromSurface\0"));
        if (!windows) throw new UnsatisfiedLinkError("ANativeWindow_fromSurface");
    }

    private static boolean isArray(String type, int wanted) {
        int number = 0;
        for (int at = 1; type.charAt(at) != ')'; at++) {
            boolean array = type.charAt(at) == '[';
            while (type.charAt(at) == '[') at++;
            if (type.charAt(at) == 'L') at = type.indexOf(';', at);
            if (number++ == wanted) return array;
        }
        return false;
    }

    private static long number(Object value) {
        if (value instanceof Boolean) return (Boolean) value ? 1 : 0;
        if (value instanceof Number) return ((Number) value).longValue();
        if (value instanceof EGLObjectHandle) return ((EGLObjectHandle) value).getNativeHandle();
        if (value instanceof SurfaceHolder) return ((SurfaceHolder) value).getSurface().ddbWindow();
        if (value instanceof Surface) return ((Surface) value).ddbWindow();
        throw new UnsupportedOperationException("OpenGL cannot take " + value.getClass());
    }
    private static Object none(String result) { return object(result, 0); }
    private static Object object(String result, long value) {
        switch (result) {
            case "V": return null;
            case "Z": return (value & 0xff) != 0;
            case "I": return (int) value;
            case "J": return value;
            case "Ljava/lang/String;": return null;
            default: return EGLObjectHandle.ddbOf(result, value);
        }
    }

    /** Where the function finds a copy of an array, from {@code start} on. The array gets what the function writes. */
    private static long lend(Room room, Object array, int start, Lent lent) {
        int count = Array.getLength(array);
        if (start < 0 || start > count) throw new IllegalArgumentException("offset " + start);
        int size = array instanceof byte[] || array instanceof boolean[] ? 1 : array instanceof short[] ? 2 : array instanceof int[] || array instanceof float[] ? 4 : 8;
        // The same array may be there for two things that the function tells.
        Long known = lent.arrays.get(array);
        if (known != null) return known + (long) start * size;
        int bytes = Math.multiplyExact(count, size);
        int from = room.take(bytes);
        ByteBuffer part = part(room.memory, from, bytes);
        if (array instanceof int[]) {
            part.asIntBuffer().put((int[]) array);
            lent.after.add(() -> part.asIntBuffer().get((int[]) array));
        } else if (array instanceof float[]) {
            part.asFloatBuffer().put((float[]) array);
            lent.after.add(() -> part.asFloatBuffer().get((float[]) array));
        } else if (array instanceof long[]) {
            part.asLongBuffer().put((long[]) array);
            lent.after.add(() -> part.asLongBuffer().get((long[]) array));
        } else if (array instanceof short[]) {
            part.asShortBuffer().put((short[]) array);
            lent.after.add(() -> part.asShortBuffer().get((short[]) array));
        } else if (array instanceof byte[]) {
            part.duplicate().put((byte[]) array);
            lent.after.add(() -> part.duplicate().get((byte[]) array));
        } else if (array instanceof boolean[]) {
            boolean[] flags = (boolean[]) array;
            for (int i = 0; i < count; i++) part.put(i, (byte) (flags[i] ? 1 : 0));
            lent.after.add(() -> { for (int i = 0; i < count; i++) flags[i] = part.get(i) != 0; });
        } else if (array instanceof EGLObjectHandle[]) {
            EGLObjectHandle[] handles = (EGLObjectHandle[]) array;
            String kind = "L" + array.getClass().getComponentType().getName().replace('.', '/') + ";";
            LongBuffer numbers = part.asLongBuffer();
            for (int i = 0; i < count; i++) numbers.put(i, handles[i] == null ? 0 : handles[i].getNativeHandle());
            lent.after.add(() -> { for (int i = 0; i < count; i++) handles[i] = numbers.get(i) == 0 ? null : EGLObjectHandle.ddbOf(kind, numbers.get(i)); });
        } else throw new UnsupportedOperationException("OpenGL cannot take " + array.getClass());
        long place = Calls.place(room.memory) + from;
        lent.arrays.put(array, place);
        return place + (long) start * size;
    }
    private static ByteBuffer part(ByteBuffer memory, int from, int size) {
        ByteBuffer part = memory.duplicate();
        part.position(from).limit(from + size);
        return part.slice().order(ByteOrder.nativeOrder());
    }

    /** Where the function finds what is in a buffer from its position on. {@code attribute} is null unless it stays. */
    private static long lend(Room room, Buffer buffer, Object attribute, Lent lent) {
        int power = buffer instanceof ByteBuffer ? 0 : buffer instanceof ShortBuffer || buffer instanceof java.nio.CharBuffer ? 1
                : buffer instanceof IntBuffer || buffer instanceof FloatBuffer ? 2 : 3;
        long place = buffer.isDirect() ? Calls.place(buffer) : -1;
        if (place >= 0) {
            if (attribute != null) KEPT.put(attribute, buffer);
            return place + ((long) buffer.position() << power);
        }
        // It is Java's own, so the function gets a copy.
        int size = Math.multiplyExact(buffer.remaining(), 1 << power);
        ByteBuffer copy;
        if (attribute == null) copy = part(room.memory, room.take(size), size);
        else KEPT.put(attribute, copy = SharedMemory.allocateDirect(size).order(ByteOrder.nativeOrder()));
        copy(buffer, copy, true);
        if (attribute == null && !buffer.isReadOnly()) lent.after.add(() -> copy(buffer, copy, false));
        return Calls.place(copy);
    }
    private static void copy(Buffer buffer, ByteBuffer copy, boolean there) {
        if (buffer instanceof ByteBuffer) {
            ByteBuffer own = ((ByteBuffer) buffer).duplicate();
            if (there) copy.duplicate().put(own); else own.put(copy.duplicate());
        } else if (buffer instanceof ShortBuffer) {
            ShortBuffer own = ((ShortBuffer) buffer).duplicate();
            if (there) copy.asShortBuffer().put(own); else own.put(copy.asShortBuffer());
        } else if (buffer instanceof IntBuffer) {
            IntBuffer own = ((IntBuffer) buffer).duplicate();
            if (there) copy.asIntBuffer().put(own); else own.put(copy.asIntBuffer());
        } else if (buffer instanceof FloatBuffer) {
            FloatBuffer own = ((FloatBuffer) buffer).duplicate();
            if (there) copy.asFloatBuffer().put(own); else own.put(copy.asFloatBuffer());
        } else if (buffer instanceof LongBuffer) {
            LongBuffer own = ((LongBuffer) buffer).duplicate();
            if (there) copy.asLongBuffer().put(own); else own.put(copy.asLongBuffer());
        } else if (buffer instanceof DoubleBuffer) {
            DoubleBuffer own = ((DoubleBuffer) buffer).duplicate();
            if (there) copy.asDoubleBuffer().put(own); else own.put(copy.asDoubleBuffer());
        } else throw new UnsupportedOperationException("OpenGL cannot take " + buffer.getClass());
    }
}
