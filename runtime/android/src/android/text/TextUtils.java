package android.text;

import java.util.Iterator;
import java.util.regex.Pattern;

/** Small things that Android's own code and apps do with text. */
public class TextUtils {
    public enum TruncateAt { START, MIDDLE, END, MARQUEE }

    public interface StringSplitter extends Iterable<String> {
        void setString(String text);
    }

    /** Splits at one character. A last part that is empty does not count. */
    public static class SimpleStringSplitter implements StringSplitter, Iterator<String> {
        private final char delimiter;
        private String text = "";
        private int next;

        public SimpleStringSplitter(char delimiter) { this.delimiter = delimiter; }

        @Override public void setString(String text) {
            this.text = text;
            next = 0;
        }
        @Override public Iterator<String> iterator() { return this; }
        @Override public boolean hasNext() { return next < text.length(); }
        @Override public String next() {
            int end = text.indexOf(delimiter, next);
            if (end < 0) end = text.length();
            String part = text.substring(next, end);
            next = end + 1;
            return part;
        }
        @Override public void remove() { throw new UnsupportedOperationException(); }
    }

    private TextUtils() { }

    public static boolean isEmpty(CharSequence text) { return text == null || text.length() == 0; }
    public static boolean equals(CharSequence one, CharSequence other) {
        if (one == other) return true;
        return one != null && other != null && one.length() == other.length() && regionMatches(one, 0, other, 0, one.length());
    }
    public static boolean regionMatches(CharSequence one, int oneStart, CharSequence other, int otherStart, int length) {
        if (oneStart < 0 || otherStart < 0 || length < 0) throw new IndexOutOfBoundsException();
        if (one.length() - oneStart < length || other.length() - otherStart < length) return false;
        for (int at = 0; at < length; at++)
            if (one.charAt(oneStart + at) != other.charAt(otherStart + at)) return false;
        return true;
    }

    public static boolean isDigitsOnly(CharSequence text) { return text.codePoints().allMatch(Character::isDigit); }
    public static int getTrimmedLength(CharSequence text) {
        int start = 0;
        int end = text.length();
        while (start < end && text.charAt(start) <= ' ') start++;
        while (end > start && text.charAt(end - 1) <= ' ') end--;
        return end - start;
    }

    public static int indexOf(CharSequence text, char wanted) { return text.toString().indexOf(wanted); }
    public static int indexOf(CharSequence text, char wanted, int start) { return text.toString().indexOf(wanted, start); }
    public static int indexOf(CharSequence text, CharSequence wanted) { return text.toString().indexOf(wanted.toString()); }
    public static int indexOf(CharSequence text, CharSequence wanted, int start) { return text.toString().indexOf(wanted.toString(), start); }
    public static int lastIndexOf(CharSequence text, char wanted) { return text.toString().lastIndexOf(wanted); }
    public static String substring(CharSequence text, int start, int end) { return text.subSequence(start, end).toString(); }

    public static String join(CharSequence delimiter, Object[] parts) { return join(delimiter, java.util.Arrays.asList(parts)); }
    public static String join(CharSequence delimiter, Iterable<?> parts) {
        StringBuilder all = new StringBuilder();
        String between = "";
        for (Object part : parts) {
            all.append(between).append(part);
            between = delimiter.toString();
        }
        return all.toString();
    }
    /** Unlike Java, nothing splits into no parts. */
    public static String[] split(String text, String expression) { return split(text, Pattern.compile(expression)); }
    public static String[] split(String text, Pattern pattern) { return text.isEmpty() ? new String[0] : pattern.split(text, -1); }

    public static CharSequence concat(CharSequence... parts) {
        StringBuilder all = new StringBuilder();
        for (CharSequence part : parts) all.append(part);
        return all.toString();
    }
    public static String htmlEncode(String text) {
        return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("'", "&#39;").replace("\"", "&quot;");
    }
}
