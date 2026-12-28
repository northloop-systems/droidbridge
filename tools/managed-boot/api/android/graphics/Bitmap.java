package android.graphics;

/** Metadata for a PixelCopy destination in the headless surface probe. */
public final class Bitmap {
    public enum Config { ARGB_8888 }
    private final int width, height;

    private Bitmap(int width, int height) {
        this.width = width;
        this.height = height;
    }

    public static Bitmap createBitmap(int width, int height, Config config) {
        if (width <= 0 || height <= 0) throw new IllegalArgumentException("invalid bitmap size");
        if (config == null) throw new NullPointerException("config");
        return new Bitmap(width, height);
    }

    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public Config getConfig() { return Config.ARGB_8888; }
}
