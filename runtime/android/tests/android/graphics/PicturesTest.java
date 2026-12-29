package android.graphics;

import ddb.testing.Check;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.zip.DeflaterOutputStream;

final class PicturesTest {
    private static final int GRAY = 0, RGB = 2, PALETTE = 3, GRAY_ALPHA = 4, RGB_ALPHA = 6;

    private static void part(DataOutputStream out, String name, byte... data) throws IOException {
        out.writeInt(data.length);
        out.writeBytes(name);
        out.write(data);
        out.writeInt(0);
    }
    private static byte[] bytes(int... values) {
        byte[] all = new byte[values.length];
        for (int i = 0; i < all.length; i++) all[i] = (byte) values[i];
        return all;
    }
    /** The lines have their filters before them. */
    private static byte[] png(int width, int height, int depth, int kind, boolean interlaced, byte[] palette, byte[] clear, int... lines) throws IOException {
        ByteArrayOutputStream file = new ByteArrayOutputStream(), packed = new ByteArrayOutputStream();
        try (DeflaterOutputStream deflater = new DeflaterOutputStream(packed)) { deflater.write(bytes(lines)); }
        DataOutputStream out = new DataOutputStream(file);
        out.write(bytes(0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'));
        part(out, "IHDR", ByteBuffer.allocate(13).putInt(width).putInt(height).put((byte) depth).put((byte) kind).putShort((short) 0).put((byte) (interlaced ? 1 : 0)).array());
        if (palette != null) part(out, "PLTE", palette);
        if (clear != null) part(out, "tRNS", clear);
        // It may be in several parts.
        part(out, "IDAT", java.util.Arrays.copyOf(packed.toByteArray(), 3));
        part(out, "IDAT", java.util.Arrays.copyOfRange(packed.toByteArray(), 3, packed.size()));
        part(out, "IEND");
        return file.toByteArray();
    }
    private static int[] read(byte[] file) {
        Bitmap bitmap = BitmapFactory.decodeByteArray(file, 0, file.length);
        int[] all = new int[bitmap.getWidth() * bitmap.getHeight()];
        bitmap.getPixels(all, 0, bitmap.getWidth(), 0, 0, bitmap.getWidth(), bitmap.getHeight());
        return all;
    }

    static void readsEachKind() throws IOException {
        Check.equal(new int[] {0xff010203, 0xff040506}, read(png(2, 1, 8, RGB, false, null, null, 0, 1, 2, 3, 4, 5, 6)));
        Check.equal(new int[] {0x04010203}, read(png(1, 1, 8, RGB_ALPHA, false, null, null, 0, 1, 2, 3, 4)));
        Check.equal(new int[] {0x02010101}, read(png(1, 1, 8, GRAY_ALPHA, false, null, null, 0, 1, 2)));
        Check.equal(new int[] {0xff112233}, read(png(1, 1, 16, RGB, false, null, null, 0, 0x11, 1, 0x22, 2, 0x33, 3)));
        Check.equal(new int[] {0xffffffff, 0xff000000, 0xffffffff}, read(png(3, 1, 1, GRAY, false, null, null, 0, 0b10100000)));
        Check.equal(new int[] {0x07010203, 0xff040506}, read(png(2, 1, 4, PALETTE, false, bytes(1, 2, 3, 4, 5, 6), bytes(7), 0, 0x01)));
        Check.equal(new int[] {0x00050505, 0xff060606}, read(png(2, 1, 8, GRAY, false, null, bytes(0, 5), 0, 5, 6)));
        Check.equal(new int[] {0x00010203, 0xff010204}, read(png(2, 1, 8, RGB, false, null, bytes(0, 1, 0, 2, 0, 3), 0, 1, 2, 3, 1, 2, 4)));
    }
    static void undoesTheFilters() throws IOException {
        int[] pixels = read(png(2, 5, 8, GRAY, false, null, null, 0, 10, 20, 1, 5, 5, 2, 1, 1, 3, 1, 1, 4, 1, 1));
        int[] gray = {10, 20, 5, 10, 6, 11, 4, 8, 5, 9};
        for (int i = 0; i < gray.length; i++) Check.equal(0xff000000 | gray[i] * 0x010101, pixels[i]);
    }
    static void readsInterlacedOnes() throws IOException {
        // Of three by three pixels, the first, the last four and the last part have some.
        int[] pixels = read(png(3, 3, 8, GRAY, true, null, null, 0, 1, 0, 3, 0, 7, 9, 0, 2, 0, 8, 0, 4, 5, 6));
        for (int i = 0; i < 9; i++) Check.equal(0xff000000 | (i + 1) * 0x010101, pixels[i]);
    }

    static void saysSoOfWhatItCannotRead() throws IOException {
        byte[] good = png(2, 1, 8, RGB, false, null, null, 0, 1, 2, 3, 4, 5, 6);
        List<byte[]> wrong = List.of(new byte[0], "GIF89a".getBytes(), java.util.Arrays.copyOf(good, 20), java.util.Arrays.copyOf(good, 50), png(0, 1, 8, RGB, false, null, null, 0), png(1 << 14, 1 << 14, 8, RGB, false, null, null, 0),
                png(1, 1, 4, RGB, false, null, null, 0, 1), png(1, 1, 3, GRAY, false, null, null, 0, 1), png(1, 1, 8, 5, false, null, null, 0, 1), png(1, 1, 16, PALETTE, false, bytes(1, 2, 3), null, 0, 0, 0),
                png(1, 1, 8, PALETTE, false, bytes(1, 2, 3), null, 0, 1), png(1, 1, 8, RGB, false, null, null, 9, 1, 2, 3), png(2, 2, 8, RGB, false, null, null, 0, 1, 2, 3));
        for (int i = 0; i < wrong.size(); i++) Check.equal(i + " null", i + " " + BitmapFactory.decodeByteArray(wrong.get(i), 0, wrong.get(i).length));
        Check.equal(null, BitmapFactory.decodeStream(null));
        Check.equal(null, BitmapFactory.decodeFile("/none"));
    }

    static void optionsAreFollowed() throws IOException {
        byte[] file = png(4, 1, 8, GRAY, false, null, null, 0, 1, 2, 3, 4);
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        Check.equal(null, BitmapFactory.decodeByteArray(file, 0, file.length, options));
        Check.equal(List.of(4, 1, "image/png"), List.of(options.outWidth, options.outHeight, options.outMimeType));
        options.inJustDecodeBounds = false;
        options.inSampleSize = 2;
        options.inMutable = true;
        options.inPreferredConfig = Bitmap.Config.RGB_565;
        Bitmap half = BitmapFactory.decodeStream(new ByteArrayInputStream(file), null, options);
        Check.equal(List.of(2, 1, true, Bitmap.Config.RGB_565, 0xff030303), List.of(half.getWidth(), half.getHeight(), half.isMutable(), half.getConfig(), half.getPixel(1, 0)));
        BitmapFactory.decodeByteArray(new byte[9], 0, 9, options);
        Check.equal(-1, options.outWidth);
        Bitmap plain = BitmapFactory.decodeByteArray(file, 0, file.length);
        Check.that(!plain.hasAlpha() && !plain.isMutable(), "it has none");
        Check.fails(IllegalStateException.class, "may not be changed", () -> plain.eraseColor(0));
    }

    static void pixelsAreCopied() {
        Bitmap bitmap = Bitmap.createBitmap(new int[] {0x80ff0000, 0xff00ff00, 0xff0000ff, 0}, 2, 2, Bitmap.Config.ARGB_8888);
        ByteBuffer out = ByteBuffer.allocate(16);
        bitmap.copyPixelsToBuffer(out);
        Check.equal(bytes(0x80, 0, 0, 0x80, 0, 0xff, 0, 0xff, 0, 0, 0xff, 0xff, 0, 0, 0, 0), out.array());
        Bitmap other = Bitmap.createBitmap(2, 2, Bitmap.Config.ARGB_8888);
        out.flip();
        other.copyPixelsFromBuffer(out);
        for (int i = 0; i < 4; i++) Check.equal(bitmap.getPixel(i % 2, i / 2), other.getPixel(i % 2, i / 2));
        ByteBuffer small = ByteBuffer.allocate(8);
        bitmap.copy(Bitmap.Config.RGB_565, false).copyPixelsToBuffer(small);
        Check.equal(bytes(0, 0x80, 0xe0, 0x07, 0x1f, 0, 0, 0), small.array());
        java.nio.IntBuffer numbers = java.nio.IntBuffer.allocate(4);
        bitmap.copyPixelsToBuffer(numbers);
        Check.equal(java.nio.ByteOrder.nativeOrder() == java.nio.ByteOrder.LITTLE_ENDIAN ? 0xff00ff00 : 0x00ff00ff, numbers.get(1));
    }
    static void partsAndSizes() {
        Bitmap bitmap = Bitmap.createBitmap(new int[] {1, 2, 3, 4, 5, 6}, 3, 2, Bitmap.Config.ARGB_8888);
        Check.equal(6, Bitmap.createBitmap(bitmap, 1, 1, 2, 1).getPixel(1, 0));
        Check.equal(List.of(12, 24), List.of(bitmap.getRowBytes(), bitmap.getByteCount()));
        Check.equal(4, Bitmap.createScaledBitmap(bitmap, 6, 4, true).getPixel(1, 3));
        Check.fails(IllegalArgumentException.class, "outside", () -> bitmap.getPixel(3, 0));
        Check.fails(IllegalArgumentException.class, "outside", () -> bitmap.setPixels(new int[9], 0, 3, 1, 0, 3, 1));
        bitmap.setPixel(0, 0, 9);
        Check.equal(9, bitmap.getPixel(0, 0));
        bitmap.recycle();
        Check.that(bitmap.isRecycled(), "it is gone");
        Check.fails(IllegalStateException.class, "recycled", () -> bitmap.getPixel(0, 0));
    }

    static void areasAreCompared() {
        Rect rect = new Rect(1, 2, 11, 22);
        rect.inset(1, 2);
        rect.offset(1, 1);
        Check.equal(new Rect(3, 5, 11, 21), rect);
        rect.offsetTo(0, 0);
        Check.equal(List.of(8, 16, 4, 8), List.of(rect.width(), rect.height(), rect.centerX(), rect.centerY()));
        Check.that(rect.contains(7, 15) && !rect.contains(8, 0) && !new Rect(1, 1, 1, 5).contains(1, 1), "its end is outside");
        Check.equal(Insets.of(3, 5, 4, 7), Insets.max(Insets.of(3, 2, 4, 1), Insets.of(1, 5, 2, 7)));
        Check.that(Insets.of(0, 0, 0, 0) == Insets.NONE && Insets.of(null) == Insets.NONE, "nothing");
    }
}
