package android.view;

/** One managed attachment generation. Never a pointer or an ANativeWindow. */
public final class Surface {
    public static final int ROTATION_0 = 0;
    private static final int MAX_LIVE = 16;
    private static int lastGeneration, live;
    private final int generation;
    private volatile boolean valid;

    Surface() { generation = 0; }

    private Surface(int id) {
        generation = id;
        valid = true;
    }

    static synchronized Surface acquire() {
        if (live >= MAX_LIVE || lastGeneration == Integer.MAX_VALUE)
            throw new IllegalStateException("surface capacity exhausted");
        Surface surface = new Surface(++lastGeneration);
        live++;
        return surface;
    }

    public boolean isValid() { return valid; }
    public int getGenerationId() { return generation; }

    public void release() {
        synchronized (Surface.class) {
            if (valid) {
                valid = false;
                live--;
            }
        }
    }
}
