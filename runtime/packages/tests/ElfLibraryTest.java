import ddb.testing.Check;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Random;

final class ElfLibraryTest {
    private static Path file;

    private static ElfLibrary read(byte[] bytes) throws IOException {
        if (file == null) file = TestFiles.folder().resolve("library");
        Files.write(file, bytes);
        return ElfLibrary.read(file);
    }
    private static void refuses(String why, byte[] bytes) { Check.fails(IOException.class, why, () -> read(bytes)); }

    static void readsWhatItSays() throws Exception {
        Check.equal(new ElfLibrary(List.of("libc.so", "liba-b.1.so"), "libgame.so", true), read(TestFiles.library(List.of("libc.so", "liba-b.1.so"), "libgame.so", "$ORIGIN")));
        Check.equal(new ElfLibrary(List.of(), null, false), read(TestFiles.library(List.of(), null, null)));
    }

    static void knowsNames() {
        for (String good : new String[] {"liba.so", "libc++_shared.so", "lib" + "x".repeat(96) + ".so"}) Check.that(ElfLibrary.isFileName(good), good);
        for (String bad : new String[] {"", "a.so", "lib.so", "liba.so.1", "liba/b.so", "lib..so", "liba..b.so", "lib a.so", "lib" + "x".repeat(97) + ".so"}) Check.that(!ElfLibrary.isFileName(bad), bad);
    }

    static void refusesOddNames() {
        refuses("invalid or repeated dependency", TestFiles.library(List.of("libc.so", "libc.so"), null, null));
        refuses("invalid or repeated dependency", TestFiles.library(List.of("/system/libc.so"), null, null));
        refuses("invalid name", TestFiles.library(List.of(), "game", null));
        refuses("unknown place", TestFiles.library(List.of(), null, "/data"));
        refuses("invalid character", TestFiles.library(List.of("lib\u00e9.so"), null, null));
        refuses("too long or cut off", TestFiles.library(List.of("lib" + "x".repeat(200) + ".so"), null, null));
        refuses("too many dependencies", TestFiles.library(Collections.nCopies(17, "libc.so"), null, null));
    }

    private static byte[] with(long[]... entries) { return TestFiles.library(List.of(entries), "\0a\0".getBytes(StandardCharsets.US_ASCII)); }
    static void refusesOddEntries() {
        refuses("name outside", with(new long[] {1, 3}));
        refuses("name outside", with(new long[] {1, -1}));
        refuses("repeated or invalid entry", with(new long[] {14, 1}, new long[] {14, 1}));
        refuses("repeated or invalid entry", with(new long[] {29, 1}, new long[] {15, 1}));
        refuses("repeated or invalid entry", with(new long[] {5, 1}));
        for (long unusual : new long[] {0x6ffffefbL, 0x6ffffefcL, 0x7ffffffdL, 0x7fffffffL}) refuses("unusual dependency", with(new long[] {unusual, 1}));
        refuses("no names", with(new long[] {0, 0}));
        refuses("cut off", TestFiles.library(List.of(new long[] {14, 1}), "\0ab".getBytes(StandardCharsets.US_ASCII)));
    }

    /** A good library with one value changed. */
    private static byte[] changed(int at, int size, long value) {
        byte[] bytes = TestFiles.library(List.of("libc.so"), "liba.so", null);
        ByteBuffer buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
        switch (size) {
            case 1 -> buffer.put(at, (byte) value);
            case 2 -> buffer.putShort(at, (short) value);
            case 4 -> buffer.putInt(at, (int) value);
            default -> buffer.putLong(at, value);
        }
        return bytes;
    }
    static void refusesDamage() throws Exception {
        for (int[] not : new int[][] {{0, 1, 0}, {4, 1, 1}, {5, 1, 2}, {6, 1, 0}, {16, 2, 2}, {18, 2, 62}, {20, 4, 2}, {52, 2, 63}}) refuses("not one", changed(not[0], not[1], not[2]));
        for (int[] list : new int[][] {{32, 8, 63}, {54, 2, 57}, {56, 2, 0}, {56, 2, 65}, {32, 8, 1 << 20}}) refuses("damaged list of segments", changed(list[0], list[1], list[2]));
        int load = 64, dynamic = 64 + 56;
        refuses("it is a program", changed(load, 4, 3));
        refuses("address that is not loaded", changed(load, 4, 4));
        refuses("nothing for the linker", changed(dynamic, 4, 4));
        refuses("damaged segment", changed(load + 32, 8, 1 << 20));
        refuses("damaged segment", changed(load + 16, 8, -1));
        refuses("damaged segment", changed(load + 40, 8, 1));
        refuses("damaged segment", changed(load + 40, 8, Long.MAX_VALUE));
        refuses("damaged part for the linker", changed(dynamic + 32, 8, 17));
        refuses("damaged part for the linker", changed(dynamic + 32, 8, 0));
        refuses("endless", changed(dynamic + 32, 8, 16));
        refuses("two places for the linker", changed(dynamic + 16, 8, 0x10000));
        refuses("overlapping segments", changed(dynamic, 4, 1));
        refuses("too small", new byte[63]);
        List<long[]> entries = new ArrayList<>(Collections.nCopies(4096, new long[] {99, 0}));
        refuses("damaged part for the linker", TestFiles.library(entries, new byte[] {0}));
        try (var large = java.nio.channels.FileChannel.open(file, java.nio.file.StandardOpenOption.WRITE)) {
            large.write(ByteBuffer.wrap(new byte[1]), ElfLibrary.MAX_SIZE);
        }
        Check.fails(IOException.class, "too large", () -> ElfLibrary.read(file));
    }

    /** Whatever is in it, it is read or refused, and nothing else happens. */
    static void damageIsNoSurprise() {
        byte[] good = TestFiles.library(List.of("libc.so", "libm.so"), "liba.so", "$ORIGIN");
        Random random = new Random(1);
        for (int i = 0; i < 10_000; i++) {
            byte[] bad = i < good.length ? Arrays.copyOf(good, i) : good.clone();
            if (i >= good.length)
                for (int times = random.nextInt(3); times >= 0; times--) bad[random.nextInt(bad.length)] = (byte) (random.nextBoolean() ? random.nextInt() : random.nextInt(4) - 1);
            try {
                read(bad);
            } catch (IOException refused) {
                // As it should be.
            }
        }
    }
}
