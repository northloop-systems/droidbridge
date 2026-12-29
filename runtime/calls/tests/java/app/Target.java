package app;

/** What the library calls and changes. */
public class Target {
    public boolean z = true;
    public byte b = -1;
    public char c = 'c';
    public short s = -300;
    public int i = 1;
    public long j = 1L << 40;
    public float f = 0.5f;
    public double d = 0.25;
    public String l = "text";
    public static boolean sz;
    public static byte sb;
    public static char sc;
    public static short ss;
    public static int si;
    public static long sj;
    public static float sf;
    public static double sd;
    public static String sl;

    public static final java.util.concurrent.atomic.AtomicInteger count = new java.util.concurrent.atomic.AtomicInteger();
    public final StringBuilder log = new StringBuilder();
    final String made;

    public Target() { made = null; }
    public Target(int number, String text, double fraction) { made = number + text + fraction; }
    @Override public String toString() { return made; }

    public boolean callZ(boolean a) { return !a; }
    public byte callB(byte a) { return (byte) (a + 1); }
    public char callC(char a) { return (char) (a + 1); }
    public short callS(short a) { return (short) (a - 1); }
    public int callI(int a, long b, float c, double d, String e, int f, float g, long h, int i, int j, double k, float l, float m, float n, float o, float p, float q, double r) {
        log.append(a).append(b).append(c).append(d).append(e).append(f).append(g).append(h).append(i).append(j).append(k).append(l).append(m).append(n).append(o).append(p).append(q).append(r).append(';');
        return -a;
    }
    public long callJ(long a) { return -a; }
    public float callF(float a) { return a / 2; }
    public double callD(double a) { return a / 2; }
    public String callL(String a) { return a + "!"; }
    public void callV(int a) { log.append("V").append(a); }
    public static boolean staticZ(boolean a) { return !a; }
    public static byte staticB(byte a) { return (byte) (a + 1); }
    public static char staticC(char a) { return (char) (a + 1); }
    public static short staticS(short a) { return (short) (a - 1); }
    public static int staticI(int a, float b) { return (int) (a * b); }
    public static long staticJ(long a) { return -a; }
    public static float staticF(float a) { return a / 2; }
    public static double staticD(double a) { return a / 2; }
    public static String staticL(String a) { return a + "?"; }
    public static void staticV() { si++; }
    public static int deeper(int left) { return left == 0 ? 0 : 1 + Natives.depth(left - 1); }
    public static void fail(String message) { throw new IllegalStateException(message); }
    public int reflect(int value) { return value * 3; }
    public void visit(int number) {
        if (!Thread.currentThread().isDaemon() || !Thread.currentThread().getName().equals("app " + number)) throw new IllegalStateException(Thread.currentThread().toString());
        count.addAndGet(Natives.addInt(number, 1));
    }

    /** Overrides everything that callNonvirtual should not reach. */
    public static class Sub extends Target {
        @Override public boolean callZ(boolean a) { throw new AssertionError(); }
        @Override public byte callB(byte a) { throw new AssertionError(); }
        @Override public char callC(char a) { throw new AssertionError(); }
        @Override public short callS(short a) { throw new AssertionError(); }
        @Override public long callJ(long a) { throw new AssertionError(); }
        @Override public float callF(float a) { throw new AssertionError(); }
        @Override public double callD(double a) { throw new AssertionError(); }
        @Override public String callL(String a) { throw new AssertionError(); }
        @Override public void callV(int a) { throw new AssertionError(); }
        @Override public int callI(int a, long b, float c, double d, String e, int f, float g, long h, int i, int j, double k, float l, float m, float n, float o, float p, float q, double r) { throw new AssertionError(); }
    }
}
