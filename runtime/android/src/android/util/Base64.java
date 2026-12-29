package android.util;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

/** Android's own, which differs from Java's in what it adds and in what it forgives. */
public class Base64 {
    public static final int DEFAULT = 0;
    public static final int NO_PADDING = 1;
    public static final int NO_WRAP = 2;
    public static final int CRLF = 4;
    public static final int URL_SAFE = 8;
    public static final int NO_CLOSE = 16;

    private static final int LINE = 76;

    private Base64() { }

    public static byte[] encode(byte[] input, int offset, int length, int flags) {
        byte[] part = new byte[length];
        System.arraycopy(input, offset, part, 0, length);
        return encode(part, flags);
    }
    public static String encodeToString(byte[] input, int flags) { return new String(encode(input, flags), StandardCharsets.US_ASCII); }
    public static String encodeToString(byte[] input, int offset, int length, int flags) {
        return new String(encode(input, offset, length, flags), StandardCharsets.US_ASCII);
    }
    public static byte[] encode(byte[] input, int flags) {
        java.util.Base64.Encoder encoder = (flags & URL_SAFE) != 0 ? java.util.Base64.getUrlEncoder() : java.util.Base64.getEncoder();
        if ((flags & NO_PADDING) != 0) encoder = encoder.withoutPadding();
        byte[] text = encoder.encode(input);
        if ((flags & NO_WRAP) != 0) return text;
        // Unlike in Java, the last line ends too.
        ByteArrayOutputStream lines = new ByteArrayOutputStream();
        for (int at = 0; at < text.length; at += LINE) {
            lines.write(text, at, Math.min(LINE, text.length - at));
            if ((flags & CRLF) != 0) lines.write('\r');
            lines.write('\n');
        }
        return lines.toByteArray();
    }

    public static byte[] decode(String text, int flags) { return decode(text.getBytes(StandardCharsets.UTF_8), flags); }
    public static byte[] decode(byte[] input, int flags) { return decode(input, 0, input.length, flags); }
    /** What is not of the alphabet does not count, but the end has to be right. */
    public static byte[] decode(byte[] input, int offset, int length, int flags) {
        ByteArrayOutputStream out = new ByteArrayOutputStream(length * 3 / 4);
        int bits = 0;
        int digits = 0;
        int padding = 0;
        for (int at = offset; at < offset + length; at++) {
            if (input[at] == '=') {
                padding++;
                continue;
            }
            int digit = digit(input[at], (flags & URL_SAFE) != 0);
            if (digit < 0) continue;
            if (padding > 0) throw bad();
            bits = bits << 6 | digit;
            if (++digits == 4) {
                out.write(bits >> 16);
                out.write(bits >> 8);
                out.write(bits);
                bits = 0;
                digits = 0;
            }
        }
        int wanted = digits == 0 ? 0 : 4 - digits;
        if (digits == 1 || padding != 0 && padding != wanted) throw bad();
        if (digits == 2) out.write(bits >> 4);
        if (digits == 3) {
            out.write(bits >> 10);
            out.write(bits >> 2);
        }
        return out.toByteArray();
    }
    private static IllegalArgumentException bad() { return new IllegalArgumentException("bad base-64"); }

    private static int digit(byte letter, boolean url) {
        if (letter >= 'A' && letter <= 'Z') return letter - 'A';
        if (letter >= 'a' && letter <= 'z') return letter - 'a' + 26;
        if (letter >= '0' && letter <= '9') return letter - '0' + 52;
        if (letter == (url ? '-' : '+')) return 62;
        return letter == (url ? '_' : '/') ? 63 : -1;
    }
}
