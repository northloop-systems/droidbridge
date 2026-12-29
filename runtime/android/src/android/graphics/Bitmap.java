package android.graphics;

import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.util.Arrays;
import java.util.Objects;

/** A picture, kept as one number for each pixel: alpha, red, green, blue. */
public final class Bitmap {
    public static final int DENSITY_NONE = 0;
    private static final int MOST_PIXELS = 1 << 26;

    public enum Config { ALPHA_8, RGB_565, ARGB_4444, ARGB_8888, RGBA_F16, HARDWARE, RGBA_1010102 }

    private final int width;
    private final int height;
    private final Config config;
    private final boolean mutable;
    /** Made when it is first needed, as some apps only want a size. */
    private int[] pixels;
    private boolean recycled;
    private boolean alpha = true;
    private int density = 160;

    private Bitmap(int width, int height, Config config, int[] pixels, boolean mutable) {
        if (width <= 0 || height <= 0 || (long) width * height > MOST_PIXELS)
            throw new IllegalArgumentException("bitmap size " + width + "x" + height);
        this.width = width;
        this.height = height;
        this.config = Objects.requireNonNull(config, "config");
        this.pixels = pixels;
        this.mutable = mutable;
    }

    public static Bitmap createBitmap(int width, int height, Config config) { return new Bitmap(width, height, config, null, true); }
    public static Bitmap createBitmap(int[] colors, int width, int height, Config config) { return createBitmap(colors, 0, width, width, height, config); }
    public static Bitmap createBitmap(int[] colors, int offset, int stride, int width, int height, Config config) {
        Bitmap made = createBitmap(width, height, config);
        made.setPixels(colors, offset, stride, 0, 0, width, height);
        return made;
    }
    public static Bitmap createBitmap(Bitmap from) { return from.copy(from.config, false); }
    public static Bitmap createBitmap(Bitmap from, int x, int y, int width, int height) {
        int[] part = new int[Math.multiplyExact(width, height)];
        from.getPixels(part, 0, width, x, y, width, height);
        return new Bitmap(width, height, from.config, part, true);
    }
    public static Bitmap createScaledBitmap(Bitmap from, int width, int height, boolean smooth) {
        Bitmap made = createBitmap(width, height, from.config);
        int[] in = from.data(), out = made.data();
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++) out[y * width + x] = in[(int) ((long) y * from.height / height) * from.width + (int) ((long) x * from.width / width)];
        return made;
    }
    /** One that was read, which nobody may change. */
    static Bitmap of(int width, int height, int[] pixels, boolean alpha) {
        Bitmap made = new Bitmap(width, height, Config.ARGB_8888, pixels, false);
        made.alpha = alpha;
        return made;
    }

    private int[] data() {
        if (recycled) throw new IllegalStateException("Can't use a recycled bitmap");
        if (pixels == null) pixels = new int[width * height];
        return pixels;
    }

    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public Config getConfig() { return config; }
    public int getDensity() { return density; }
    public void setDensity(int value) { density = value; }
    public boolean isMutable() { return mutable; }
    public boolean hasAlpha() { return alpha; }
    public void setHasAlpha(boolean value) { alpha = value; }
    public boolean isPremultiplied() { return true; }
    public void recycle() {
        recycled = true;
        pixels = null;
    }
    public boolean isRecycled() { return recycled; }
    public int getGenerationId() { return 1; }
    public void prepareToDraw() { }

    private int pixelSize() {
        switch (config) {
            case ALPHA_8: return 1;
            case RGB_565:
            case ARGB_4444: return 2;
            case RGBA_F16: return 8;
            default: return 4;
        }
    }
    public int getRowBytes() { return width * pixelSize(); }
    public int getByteCount() { return getRowBytes() * height; }
    public int getAllocationByteCount() { return getByteCount(); }

    public Bitmap copy(Config wanted, boolean changeable) {
        Bitmap made = new Bitmap(width, height, wanted, data().clone(), changeable);
        made.alpha = alpha;
        return made;
    }

    private void check(int x, int y, int columns, int rows) {
        if (x < 0 || y < 0 || columns < 0 || rows < 0 || x > width - columns || y > height - rows)
            throw new IllegalArgumentException("outside of the bitmap");
    }
    private void checkMutable() { if (!mutable) throw new IllegalStateException("the bitmap may not be changed"); }

    public int getPixel(int x, int y) {
        check(x, y, 1, 1);
        return data()[y * width + x];
    }
    public void getPixels(int[] out, int offset, int stride, int x, int y, int columns, int rows) {
        check(x, y, columns, rows);
        for (int row = 0; row < rows; row++) System.arraycopy(data(), (y + row) * width + x, out, offset + row * stride, columns);
    }
    public void setPixel(int x, int y, int color) {
        checkMutable();
        check(x, y, 1, 1);
        data()[y * width + x] = color;
    }
    public void setPixels(int[] in, int offset, int stride, int x, int y, int columns, int rows) {
        checkMutable();
        check(x, y, columns, rows);
        for (int row = 0; row < rows; row++) System.arraycopy(in, offset + row * stride, data(), (y + row) * width + x, columns);
    }
    public void eraseColor(int color) {
        checkMutable();
        Arrays.fill(data(), color);
    }

    /** As Android has it in memory: red, green, blue, alpha, and the colours less the more a pixel can be seen through. */
    public void copyPixelsToBuffer(Buffer out) {
        if (out instanceof ByteBuffer) {
            ByteBuffer bytes = (ByteBuffer) out;
            for (int color : data()) put(bytes, color);
        } else if (out instanceof IntBuffer) {
            ByteBuffer one = ByteBuffer.allocate(4).order(java.nio.ByteOrder.nativeOrder());
            for (int color : data()) {
                one.clear();
                put(one, color);
                ((IntBuffer) out).put(one.getInt(0));
            }
        } else throw new UnsupportedOperationException("only bytes and integers can be copied");
    }
    private void put(ByteBuffer out, int color) {
        int a = color >>> 24, r = part(color >> 16, a), g = part(color >> 8, a), b = part(color, a);
        switch (config) {
            case ALPHA_8: out.put((byte) a); break;
            case RGB_565: pair(out, (r >> 3) << 11 | (g >> 2) << 5 | b >> 3); break;
            case ARGB_4444: pair(out, (r >> 4) << 12 | (g >> 4) << 8 | (b >> 4) << 4 | a >> 4); break;
            case ARGB_8888:
            case HARDWARE: out.put((byte) r).put((byte) g).put((byte) b).put((byte) a); break;
            default: throw new UnsupportedOperationException("bitmap of kind " + config);
        }
    }
    private static void pair(ByteBuffer out, int value) { out.put((byte) value).put((byte) (value >> 8)); }
    private static int part(int color, int a) { return ((color & 0xff) * a + 127) / 255; }

    public void copyPixelsFromBuffer(Buffer in) {
        checkMutable();
        if (!(in instanceof ByteBuffer) || config != Config.ARGB_8888) throw new UnsupportedOperationException("only bytes of ARGB_8888 can be copied");
        ByteBuffer bytes = (ByteBuffer) in;
        int[] all = data();
        for (int i = 0; i < all.length; i++) {
            int r = bytes.get() & 0xff, g = bytes.get() & 0xff, b = bytes.get() & 0xff, a = bytes.get() & 0xff;
            all[i] = a << 24 | whole(r, a) << 16 | whole(g, a) << 8 | whole(b, a);
        }
    }
    private static int whole(int color, int a) { return a == 0 ? 0 : Math.min(255, (color * 255 + a / 2) / a); }
}
