package android.view;

import android.content.res.Resources;
import ddb.runtime.Gl;

/** One picture of a SurfaceView, from its creation until the view leaves the window. */
public final class Surface {
    public static final int ROTATION_0 = 0;
    private static final int MAX_LIVE = 16;

    private static int lastGeneration;
    private static int live;

    private final int generation;
    /** The generation, the width and the height, so that all are read at once. 0 once it is gone. */
    private volatile long geometry;

    Surface() { generation = 0; }

    private Surface(int generation, int width, int height) {
        this.generation = generation;
        geometry = pack(generation, width, height);
    }

    private static long pack(int generation, int width, int height) {
        int most = Resources.DDB_MAX_DIMENSION;
        if (generation < 1 || width < 1 || width > most || height < 1 || height > most)
            throw new IllegalArgumentException("surface size " + width + "x" + height);
        return (long) generation << 32 | (long) width << 16 | height;
    }

    static synchronized Surface acquire(int width, int height) {
        if (live >= MAX_LIVE || lastGeneration == Integer.MAX_VALUE) throw new IllegalStateException("too many surfaces");
        Surface surface = new Surface(lastGeneration + 1, width, height);
        lastGeneration++;
        live++;
        return surface;
    }

    void resize(int width, int height) {
        synchronized (Surface.class) {
            if (!isValid()) throw new IllegalStateException("surface is gone");
            geometry = pack(generation, width, height);
        }
    }

    public boolean isValid() { return geometry != 0; }
    public int getGenerationId() { return generation; }

    /** The window of the app's ARM64 side for this. ANativeWindow_fromSurface has the right shape for a method. */
    public long ddbWindow() {
        Gl.prepareWindows();
        return window();
    }
    private native long window();

    /** For the bridge, which gives the ARM64 side the window that belongs to it. */
    public long ddbGeometrySnapshot() { return geometry; }

    public void release() {
        synchronized (Surface.class) {
            if (!isValid()) return;
            geometry = 0;
            live--;
        }
    }
}
