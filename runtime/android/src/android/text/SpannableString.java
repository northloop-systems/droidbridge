package android.text;

/** A text that stays, with marks that may change. */
public class SpannableString implements CharSequence, Spannable {
    private final String text;
    private final Marks marks = new Marks();

    public SpannableString(CharSequence source) {
        text = source.toString();
        marks.copy(source, 0, source.length());
    }
    public static SpannableString valueOf(CharSequence source) {
        return source instanceof SpannableString ? (SpannableString) source : new SpannableString(source);
    }

    @Override public final int length() { return text.length(); }
    @Override public final char charAt(int at) { return text.charAt(at); }
    @Override public final CharSequence subSequence(int start, int end) { return new SpannableStringBuilder(this, start, end); }
    @Override public final String toString() { return text; }
    @Override public boolean equals(Object other) { return other instanceof Spanned && text.equals(other.toString()); }
    @Override public int hashCode() { return text.hashCode(); }

    @Override public void setSpan(Object mark, int start, int end, int flags) {
        if (end > text.length()) throw new IndexOutOfBoundsException("span to " + end + " of " + text.length());
        marks.set(mark, start, end, flags);
    }
    @Override public void removeSpan(Object mark) { marks.remove(mark); }
    @Override public <T> T[] getSpans(int start, int end, Class<T> type) { return marks.get(start, end, type); }
    @Override public int getSpanStart(Object mark) { return marks.start(mark); }
    @Override public int getSpanEnd(Object mark) { return marks.end(mark); }
    @Override public int getSpanFlags(Object mark) { return marks.flags(mark); }
    @Override public int nextSpanTransition(int start, int limit, Class<?> type) { return marks.next(start, limit, type); }
}
