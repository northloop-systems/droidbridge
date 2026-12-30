package android.text;

/** A text that may change, and its marks move along. */
public class SpannableStringBuilder implements CharSequence, Spannable, Editable, Appendable {
    private final StringBuilder text = new StringBuilder();
    private final Marks marks = new Marks();
    private InputFilter[] filters = {};

    public SpannableStringBuilder() { this(""); }
    public SpannableStringBuilder(CharSequence source) { this(source, 0, source.length()); }
    public SpannableStringBuilder(CharSequence source, int start, int end) {
        text.append(source, start, end);
        marks.copy(source, start, end);
    }
    public static SpannableStringBuilder valueOf(CharSequence source) {
        return source instanceof SpannableStringBuilder ? (SpannableStringBuilder) source : new SpannableStringBuilder(source);
    }

    @Override public int length() { return text.length(); }
    @Override public char charAt(int at) { return text.charAt(at); }
    @Override public CharSequence subSequence(int start, int end) { return new SpannableStringBuilder(this, start, end); }
    @Override public String toString() { return text.toString(); }
    @Override public boolean equals(Object other) { return other instanceof Spanned && toString().equals(other.toString()); }
    @Override public int hashCode() { return toString().hashCode(); }

    @Override public SpannableStringBuilder replace(int start, int end, CharSequence source, int from, int to) {
        CharSequence taken = source;
        int first = from, last = to;
        for (InputFilter filter : filters) {
            CharSequence other = filter.filter(taken, first, last, this, start, end);
            if (other == null) continue;
            taken = other;
            first = 0;
            last = other.length();
        }
        CharSequence kept = taken.subSequence(first, last);
        TextWatcher[] watchers = getSpans(0, length(), TextWatcher.class);
        for (TextWatcher each : watchers) each.beforeTextChanged(this, start, end - start, kept.length());
        text.replace(start, end, kept.toString());
        marks.replaced(start, end, kept.length());
        marks.copy(kept, 0, kept.length(), start);
        for (TextWatcher each : watchers) each.onTextChanged(this, start, end - start, kept.length());
        for (TextWatcher each : watchers) each.afterTextChanged(this);
        return this;
    }
    @Override public SpannableStringBuilder replace(int start, int end, CharSequence source) { return replace(start, end, source, 0, source.length()); }
    @Override public SpannableStringBuilder insert(int at, CharSequence source, int from, int to) { return replace(at, at, source, from, to); }
    @Override public SpannableStringBuilder insert(int at, CharSequence source) { return replace(at, at, source); }
    @Override public SpannableStringBuilder delete(int start, int end) { return replace(start, end, ""); }
    @Override public SpannableStringBuilder append(CharSequence source) { return replace(length(), length(), source); }
    @Override public SpannableStringBuilder append(CharSequence source, int from, int to) { return replace(length(), length(), source, from, to); }
    @Override public SpannableStringBuilder append(char one) { return append(String.valueOf(one)); }
    public SpannableStringBuilder append(CharSequence source, Object mark, int flags) {
        int start = length();
        append(source);
        setSpan(mark, start, length(), flags);
        return this;
    }
    @Override public void clear() { delete(0, length()); }
    @Override public void setFilters(InputFilter[] value) { filters = value.clone(); }
    @Override public InputFilter[] getFilters() { return filters.clone(); }

    @Override public void setSpan(Object mark, int start, int end, int flags) {
        if (end > text.length()) throw new IndexOutOfBoundsException("span to " + end + " of " + text.length());
        marks.set(mark, start, end, flags);
    }
    @Override public void removeSpan(Object mark) { marks.remove(mark); }
    @Override public void clearSpans() { marks.clear(); }
    @Override public <T> T[] getSpans(int start, int end, Class<T> type) { return marks.get(start, end, type); }
    @Override public int getSpanStart(Object mark) { return marks.start(mark); }
    @Override public int getSpanEnd(Object mark) { return marks.end(mark); }
    @Override public int getSpanFlags(Object mark) { return marks.flags(mark); }
    @Override public int nextSpanTransition(int start, int limit, Class<?> type) { return marks.next(start, limit, type); }
}
