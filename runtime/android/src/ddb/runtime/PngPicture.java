package ddb.runtime;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.zip.InflaterInputStream;

/** Reads a PNG picture (www.w3.org/TR/png-3). */
public final class PngPicture {
    private static final byte[] MARK = {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'};
    private static final int MOST_PIXELS = 1 << 26;
    private static final int GRAY = 0, RGB = 2, PALETTE = 3, GRAY_ALPHA = 4, RGB_ALPHA = 6;
    /** For interlaced pictures: where each of the seven parts begins, and its steps. */
    private static final int[][] PARTS = {{0, 0, 8, 8}, {4, 0, 8, 8}, {0, 4, 4, 8}, {2, 0, 4, 4}, {0, 2, 2, 4}, {1, 0, 2, 2}, {0, 1, 1, 2}};

    public final int width;
    public final int height;
    private final int depth;
    private final int kind;
    private final boolean interlaced;
    private final ByteArrayOutputStream packed = new ByteArrayOutputStream();
    private byte[] palette = {};
    private byte[] clear;

    public static boolean is(byte[] file) { return file.length > MARK.length && Arrays.equals(Arrays.copyOf(file, MARK.length), MARK); }

    public PngPicture(byte[] file) throws IOException {
        if (!is(file)) throw new IOException("not a PNG picture");
        ByteBuffer in = ByteBuffer.wrap(file);
        in.position(MARK.length);
        byte[] head = null;
        while (in.remaining() >= 12) {
            int length = in.getInt();
            byte[] name = new byte[4];
            in.get(name);
            if (length < 0 || length > in.remaining() - 4) throw new IOException("a part of the PNG picture is missing");
            byte[] data = new byte[length];
            in.get(data);
            in.getInt();
            String part = new String(name, StandardCharsets.US_ASCII);
            if (part.equals("IEND")) break;
            switch (part) {
                case "IHDR": head = data; break;
                case "PLTE": palette = data; break;
                case "tRNS": clear = data; break;
                case "IDAT": packed.write(data); break;
                default: // Nothing that is needed to show it.
            }
        }
        if (head == null || head.length != 13) throw new IOException("the PNG picture has no size");
        ByteBuffer sizes = ByteBuffer.wrap(head);
        width = sizes.getInt();
        height = sizes.getInt();
        depth = sizes.get();
        kind = sizes.get();
        if (width < 1 || height < 1 || (long) width * height > MOST_PIXELS) throw new IOException("PNG picture of " + width + "x" + height);
        if (!Arrays.asList(1, 2, 4, 8, 16).contains(depth) || channels() == 0 || depth < 8 && kind != GRAY && kind != PALETTE || depth == 16 && kind == PALETTE)
            throw new IOException("unknown kind of PNG picture");
        interlaced = head[12] == 1;
    }

    private int channels() {
        switch (kind) {
            case GRAY:
            case PALETTE: return 1;
            case GRAY_ALPHA: return 2;
            case RGB: return 3;
            case RGB_ALPHA: return 4;
            default: return 0;
        }
    }

    public boolean hasAlpha() { return kind == GRAY_ALPHA || kind == RGB_ALPHA || clear != null; }

    /** One number for each pixel: alpha, red, green, blue. */
    public int[] pixels() throws IOException {
        int[] out = new int[width * height];
        try (DataInputStream in = new DataInputStream(new InflaterInputStream(new ByteArrayInputStream(packed.toByteArray())))) {
            if (interlaced) for (int[] part : PARTS) read(in, out, part[0], part[1], part[2], part[3]);
            else read(in, out, 0, 0, 1, 1);
        }
        return out;
    }

    private void read(DataInputStream in, int[] out, int startX, int startY, int stepX, int stepY) throws IOException {
        int columns = (width - startX + stepX - 1) / stepX;
        if (columns <= 0) return;
        int bits = channels() * depth, back = Math.max(1, bits / 8);
        byte[] before = new byte[(columns * bits + 7) / 8], line = new byte[before.length];
        for (int y = startY; y < height; y += stepY) {
            int filter = in.readUnsignedByte();
            in.readFully(line);
            restore(filter, line, before, back);
            for (int i = 0; i < columns; i++) out[y * width + startX + i * stepX] = color(line, i);
            byte[] other = before;
            before = line;
            line = other;
        }
    }

    private static void restore(int filter, byte[] line, byte[] before, int back) throws IOException {
        for (int i = 0; i < line.length; i++) {
            int left = i < back ? 0 : line[i - back] & 0xff, up = before[i] & 0xff, corner = i < back ? 0 : before[i - back] & 0xff;
            int guess;
            switch (filter) {
                case 0: return;
                case 1: guess = left; break;
                case 2: guess = up; break;
                case 3: guess = (left + up) / 2; break;
                case 4: guess = nearest(left, up, corner); break;
                default: throw new IOException("unknown filter in a PNG picture");
            }
            line[i] += (byte) guess;
        }
    }
    private static int nearest(int left, int up, int corner) {
        int wanted = left + up - corner, toLeft = Math.abs(wanted - left), toUp = Math.abs(wanted - up), toCorner = Math.abs(wanted - corner);
        if (toLeft <= toUp && toLeft <= toCorner) return left;
        return toUp <= toCorner ? up : corner;
    }

    /** As it is in the file. */
    private int sample(byte[] line, int at) {
        if (depth == 16) return (line[at * 2] & 0xff) << 8 | line[at * 2 + 1] & 0xff;
        if (depth == 8) return line[at] & 0xff;
        int shift = 8 - depth - at * depth % 8;
        return line[at * depth / 8] >> shift & (1 << depth) - 1;
    }
    private int scaled(int sample) { return depth == 16 ? sample >> 8 : sample * 255 / ((1 << depth) - 1); }

    private int color(byte[] line, int column) throws IOException {
        int at = column * channels(), first = sample(line, at);
        switch (kind) {
            case PALETTE:
                if (first * 3 + 2 >= palette.length) throw new IOException("a colour of the PNG picture is missing");
                return argb(clear != null && first < clear.length ? clear[first] & 0xff : 255, palette[first * 3], palette[first * 3 + 1], palette[first * 3 + 2]);
            case GRAY:
                return argb(isClear(first, 0) ? 0 : 255, scaled(first), scaled(first), scaled(first));
            case GRAY_ALPHA:
                return argb(scaled(sample(line, at + 1)), scaled(first), scaled(first), scaled(first));
            default:
                int green = sample(line, at + 1), blue = sample(line, at + 2);
                int alpha = kind == RGB_ALPHA ? scaled(sample(line, at + 3)) : isClear(first, 0) && isClear(green, 1) && isClear(blue, 2) ? 0 : 255;
                return argb(alpha, scaled(first), scaled(green), scaled(blue));
        }
    }
    /** One colour can stand for nothing. */
    private boolean isClear(int sample, int channel) {
        return clear != null && clear.length >= channel * 2 + 2 && sample == ((clear[channel * 2] & 0xff) << 8 | clear[channel * 2 + 1] & 0xff);
    }
    private static int argb(int alpha, int red, int green, int blue) { return alpha << 24 | (red & 0xff) << 16 | (green & 0xff) << 8 | blue & 0xff; }
}
