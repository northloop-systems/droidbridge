package android.view;

/** One managed attachment generation. Never a pointer or an ANativeWindow. */
public final class Surface {
    public static final int ROTATION_0 = 0;
    private static final int MAX_LIVE = 16;
    private static int lastGeneration, live;
    private final int generation;
    // Zero is retired/invalid; otherwise generation:width:height form one
    // volatile, atomic observation. No caller-provided dimensions are trusted.
    private volatile long geometry;

    Surface() { generation = 0; }

    private Surface(int id, int width, int height) {
        generation = id;
        geometry = packed(id, width, height);
    }

    private static long packed(int id, int width, int height) {
        int max = android.content.res.Resources.DDB_MAX_DIMENSION;
        if (id < 1 || width < 1 || width > max || height < 1 || height > max)
            throw new IllegalArgumentException("surface geometry bounds");
        return ((long) id << 32) | ((long) width << 16) | height;
    }

    static synchronized Surface acquire(int width, int height) {
        if (live >= MAX_LIVE || lastGeneration == Integer.MAX_VALUE)
            throw new IllegalStateException("surface capacity exhausted");
        Surface surface = new Surface(lastGeneration + 1, width, height);
        lastGeneration++;
        live++;
        return surface;
    }

    void resize(int width, int height) {
        synchronized (Surface.class) {
            if (geometry == 0) throw new IllegalStateException("retired surface geometry");
            geometry = packed(generation, width, height);
        }
    }

    public boolean isValid() { return geometry != 0; }
    public int getGenerationId() { return generation; }

    /** Trusted host reads one current managed generation+geometry snapshot. */
    public long ddbGeometrySnapshot() { return geometry; }

    public void release() {
        synchronized (Surface.class) {
            if (geometry != 0) {
                geometry = 0;
                live--;
            }
        }
    }
}
