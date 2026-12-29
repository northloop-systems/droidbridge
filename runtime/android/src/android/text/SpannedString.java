package android.text;

/** A text and marks that both stay. */
public final class SpannedString implements CharSequence, Spanned {
    private final SpannableString text;

    public SpannedString(CharSequence source) { text = new SpannableString(source); }
    public static SpannedString valueOf(CharSequence source) {
        return source instanceof SpannedString ? (SpannedString) source : new SpannedString(source);
    }

    @Override public int length() { return text.length(); }
    @Override public char charAt(int at) { return text.charAt(at); }
    @Override public CharSequence subSequence(int start, int end) { return new SpannedString(text.subSequence(start, end)); }
    @Override public String toString() { return text.toString(); }
    @Override public boolean equals(Object other) { return text.equals(other); }
    @Override public int hashCode() { return text.hashCode(); }

    @Override public <T> T[] getSpans(int start, int end, Class<T> type) { return text.getSpans(start, end, type); }
    @Override public int getSpanStart(Object mark) { return text.getSpanStart(mark); }
    @Override public int getSpanEnd(Object mark) { return text.getSpanEnd(mark); }
    @Override public int getSpanFlags(Object mark) { return text.getSpanFlags(mark); }
    @Override public int nextSpanTransition(int start, int limit, Class<?> type) { return text.nextSpanTransition(start, limit, type); }
}
