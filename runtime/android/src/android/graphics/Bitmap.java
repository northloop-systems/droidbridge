package android.graphics;

import java.util.Objects;

/** Only the size of a picture. Nothing in DroidBridge draws into one. */
public final class Bitmap {
    public enum Config { ARGB_8888 }

    private final int width;
    private final int height;

    private Bitmap(int width, int height) {
        this.width = width;
        this.height = height;
    }

    public static Bitmap createBitmap(int width, int height, Config config) {
        if (width <= 0 || height <= 0) throw new IllegalArgumentException("bitmap size " + width + "x" + height);
        Objects.requireNonNull(config, "config");
        return new Bitmap(width, height);
    }

    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public Config getConfig() { return Config.ARGB_8888; }
}
