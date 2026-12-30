package libcore.io;

import ddb.testing.Check;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

final class MemoryTest {
    static void readsAndWrites() throws Exception {
        Class<?> type = Class.forName("sun.misc.Unsafe");
        Field only = type.getDeclaredField("theUnsafe");
        Method take = type.getMethod("allocateMemory", long.class), give = type.getMethod("freeMemory", long.class);
        only.setAccessible(true);
        Object unsafe = only.get(null);
        long place = (long) take.invoke(unsafe, 16L);
        try {
            Memory.pokeLong(place, 0x0102030405060708L, false);
            Check.equal(0x0102030405060708L, Memory.peekLong(place, false));
            Check.equal(0x0807060504030201L, Memory.peekLong(place, true));
            Memory.pokeLong(place, 1, true);
            Check.equal((byte) 1, Memory.peekByte(place + 7));
            Memory.pokeInt(place, 0x01020304, false);
            Check.equal(0x04030201, Memory.peekInt(place, true));
            Memory.pokeInt(place, 0x01020304, true);
            Check.equal(0x04030201, Memory.peekInt(place, false));
            Memory.pokeByte(place, (byte) -5);
            Check.equal((byte) -5, Memory.peekByte(place));
            Memory.pokeByteArray(place + 1, new byte[] {9, 8, 7, 6}, 1, 3);
            byte[] all = new byte[5];
            Memory.peekByteArray(place, all, 1, 4);
            Check.equal(new byte[] {0, -5, 8, 7, 6}, all);
            Check.fails(ArrayIndexOutOfBoundsException.class, "3 more of 5", () -> Memory.peekByteArray(place, all, 3, 3));
        } finally {
            give.invoke(unsafe, place);
        }
    }
}
