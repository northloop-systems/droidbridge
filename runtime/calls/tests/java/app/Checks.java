package app;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicReference;

/** One method for each test in tests/calls. */
public final class Checks {
    private static void same(Object wanted, Object got) {
        if (!wanted.equals(got)) throw new AssertionError("wanted " + shorten(wanted) + ", got " + shorten(got));
    }
    private static String shorten(Object value) { String text = String.valueOf(value); return text.length() > 300 ? text.length() + " letters " + text.substring(0, 300) : text; }
    private static <T extends Throwable> T fails(Class<T> type, Runnable work) {
        try { work.run(); } catch (Throwable failure) { return type.cast(failure); }
        throw new AssertionError("no " + type);
    }

    public static void values() {
        same(true, Natives.not(false));
        same(false, Natives.not(true));
        same((byte) -56, Natives.addByte((byte) 100, (byte) 100));
        same('\uffff', Natives.nextChar('\ufffe'));
        same((short) -32768, Natives.addShort((short) 32767, (short) 1));
        same(-3, Natives.addInt(4, -7));
        same(-1L, Natives.addLong(Long.MAX_VALUE, Long.MIN_VALUE));
        same(-0.75f, Natives.halfFloat(-1.5f));
        same(Double.MIN_NORMAL, Natives.halfDouble(Double.MIN_NORMAL * 2));
        same("1 -2 65535 -4 -5 -6 7.5 8.5 nine 10 11.5 -12 13.5 -14 15.5 16.5 17.5 18.5 19.5 -20 21.5 22.5 -23",
                Natives.all(true, (byte) -2, '\uffff', (short) -4, -5, -6, 7.5f, 8.5, "nine", 10, 11.5f, -12, 13.5, (short) -14, 15.5f, 16.5, 17.5f, 18.5, 19.5f, (byte) -20, 21.5, 22.5f, -23));
        Natives object = new Natives();
        if (object.self() != object || Natives.own() != Natives.class) throw new AssertionError();
    }

    public static void methods() {
        Target target = new Target();
        // Each kind three ways: with dots, with a list and with an array.
        same("good", Natives.callEach(target, new Target.Sub()));
        String one = "710995116277761.52.5e8-30.51099511627777910.250.10.20.30.40.51.5-9.75;";
        same(one + "V1" + one + "V2" + one + "V3", target.log.toString());
        same(3, Target.si);
        same("5x1.5", String.valueOf(Natives.make(5, "x", 1.5)));
    }

    public static void fields() {
        Target target = new Target();
        same("1 -1 99 -300 1 1099511627776 0.5 0.25 text", Natives.fields(target));
        same("false2d-1-25-61.752.75other", "" + target.z + target.b + target.c + target.s + target.i + target.j + target.f + target.d + target.l);
        same("true3e-4-55-71.252.25static", "" + Target.sz + Target.sb + Target.sc + Target.ss + Target.si + Target.sj + Target.sf + Target.sd + Target.sl);
    }

    public static void nested() { same(50, Natives.depth(50)); }

    public static void exceptions() {
        same("a", fails(IllegalArgumentException.class, () -> Natives.failing("a")).getMessage());
        if (fails(IllegalArgumentException.class, () -> Natives.failing(null)).getMessage() != null) throw new AssertionError();
        same("caught from Java", Natives.caught(new Target()));
        same("no/such/Thing", Natives.missingClass("no/such/Thing"));
        same("good", Natives.missingClass("app/Target"));
        same("good", Natives.missingClass("[Lapp/Target;"));
        same("good", Natives.missingClass("[[I"));
    }

    public static void reflection() throws Exception {
        same(21 + 5, Natives.reflected(Target.class.getMethod("reflect", int.class), Target.class.getConstructor(int.class, String.class, double.class), Target.class.getField("i"), new Target()));
    }

    /** An app's own code may ask Java to load a library, which has to go to the app's side. */
    public static void libraries() throws Exception {
        for (Object reflected : new Object[] {null, System.class.getMethod("load", String.class)})
            same(true, fails(UnsatisfiedLinkError.class, () -> Natives.loads("load", "/a/libodd.so", reflected)).getMessage().startsWith("/fixture/libodd.so: "));
        same(true, fails(UnsatisfiedLinkError.class, () -> Natives.loads("loadLibrary", "odd", null)).getMessage().startsWith("/fixture/libodd.so: "));
    }

    public static void strings() {
        char[] large = new char[100_003];
        for (int i = 0; i < large.length; i++) large[i] = (char) (i * 7 % 0xd000);
        for (String text : new String[] {"", "a", "zero\0inside", "\u00e4\u20ac\ud83d\ude00", "half \ud83d and \ude00", new String(large)}) {
            same(text, Natives.copy(text));
            same(text, Natives.copyUtf(text));
        }
        same(2 + 3 + 4 + 2, Natives.lengthUtf("\u00e4\u20ac\ud83d\ude00\0"));
        same(0, Natives.lengthUtf(""));
        same("bcd", Natives.part("abcde", 1, 3, false));
        same("\u20accd", Natives.part("a\u20accde", 1, 3, true));
        same("", Natives.part("abc", 3, 0, true));
        same(new String(large, 5, 90_000), Natives.part(new String(large), 5, 90_000, false));
        for (boolean utf : new boolean[] {false, true}) {
            fails(StringIndexOutOfBoundsException.class, () -> Natives.part("abc", 2, 2, utf));
            fails(StringIndexOutOfBoundsException.class, () -> Natives.part("abc", -1, 1, utf));
            fails(StringIndexOutOfBoundsException.class, () -> Natives.part("abc", 1, -1, utf));
        }
    }

    public static void arrays() {
        boolean[] z = {true, false};
        byte[] b = {1, -2};
        char[] c = {3, 4};
        short[] s = {5, -6};
        int[] i = new int[50_001];
        for (int n = 0; n < i.length; n++) i[n] = n * 3;
        long[] j = {1L << 40, -7};
        float[] f = {0.5f, -1.5f};
        double[] d = new double[20_000];
        d[19_999] = 0.125;
        Natives.twice(z, b, c, s, i, j, f, d);
        same("[false, true][2, -4]" + "\6\b" + "[10, -12][2199023255552, -14][1.0, -3.0]0.25", Arrays.toString(z) + Arrays.toString(b) + new String(c) + Arrays.toString(s) + Arrays.toString(j) + Arrays.toString(f) + d[19_999]);
        for (int n = 0; n < i.length; n++) same(n * 6, i[n]);
        Natives.twice(new boolean[0], new byte[0], new char[0], new short[0], new int[0], new long[0], new float[0], new double[0]);

        int[] three = {1, 2, 3};
        Natives.onlyLooks(three, 2);
        same("[1, 2, 3]", Arrays.toString(three));
        Natives.onlyLooks(three, 1);
        same("[9, 2, 3]", Arrays.toString(three));
        same("[2, 3]", Arrays.toString(Natives.region(three, 1, 2)));
        same(20_000, Natives.region(i, 30_001, 20_000).length);
        same(50_000 * 6, Natives.region(i, 30_001, 20_000)[19_999]);
        fails(ArrayIndexOutOfBoundsException.class, () -> Natives.region(three, 2, 2));
        fails(ArrayIndexOutOfBoundsException.class, () -> Natives.region(three, -1, 1));
        byte[] large = new byte[200_000];
        Natives.setRegion(large, 1, 199_998);
        same("0 1 " + (byte) 199_998 + " 0", large[0] + " " + large[1] + " " + large[199_998] + " " + large[199_999]);
        fails(ArrayIndexOutOfBoundsException.class, () -> Natives.setRegion(large, 0, 200_001));
        same("[x, x, null]", Arrays.toString(Natives.objects("x", 3)));
    }

    public static void memory() {
        // Memory of the app, of all kinds of sizes
        for (int size : new int[] {1, 100, 4096, 5000, 3_000_000}) {
            ByteBuffer buffer = Natives.give(size);
            same(size, buffer.capacity());
            for (int n = 0; n < size; n++) same((byte) n, buffer.get(n));
            Natives.fill(7);
            for (int n = 0; n < size; n++) same((byte) 7, buffer.get(n));
            for (int n = 0; n < size; n++) buffer.put(n, (byte) 2);
            same(2 * size, Natives.sum(buffer));
            // Again, now that it is shared
            same((byte) (size - 1), Natives.give(size).get(size - 1));
            Natives.release();
        }
        // Memory of Java
        ByteBuffer memory = Natives.memory;
        memory.position(4096).limit(4096 + 10);
        ByteBuffer slice = memory.slice();
        for (int n = 0; n < 10; n++) slice.put(n, (byte) n);
        same(45, Natives.sum(slice));
        same(-1, Natives.sum(ByteBuffer.allocateDirect(10)));
        same(-1, Natives.sum(ByteBuffer.allocate(10)));
    }

    public static void threads() throws InterruptedException {
        Target target = new Target();
        same(true, Natives.threads(20, target));
        // Each sum is one more than the number of its thread.
        same(20 * 21 / 2, Target.count.get());
        AtomicReference<Throwable> failure = new AtomicReference<>();
        // More than there are channels, but not at the same time.
        for (int round = 0; round < 20; round++) {
            Thread[] threads = new Thread[20];
            for (int i = 0; i < threads.length; i++) {
                int number = i;
                threads[i] = new Thread(() -> { for (int n = 0; n < 50; n++) same(number + n, Natives.addInt(number, n)); same(7, Natives.depth(7)); });
                threads[i].setUncaughtExceptionHandler((thread, thrown) -> failure.set(thrown));
                threads[i].start();
            }
            for (Thread thread : threads) thread.join();
        }
        if (failure.get() != null) throw new AssertionError(failure.get());
    }

    public static void others() {
        same(11, Natives.registered(1));
        same(101, Natives.registeredTwice(1));
        same(0x0001_0006, Natives.version());
        same(true, Natives.references(new Object()));
    }

    /** How long a call takes, for people to read. */
    public static void speed() {
        long start = System.nanoTime();
        for (int i = 0; i < 100_000; i++) Natives.nothing(i);
        System.out.println("call " + (System.nanoTime() - start) / 100_000 + " ns");
        byte[] values = new byte[4 << 20];
        start = System.nanoTime();
        for (int i = 0; i < 20; i++) Natives.bytes(values);
        System.out.println("4 MiB there and back " + (System.nanoTime() - start) / 20_000 + " us");
    }
}
