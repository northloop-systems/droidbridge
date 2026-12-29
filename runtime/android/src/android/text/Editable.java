package android.text;

public interface Editable extends CharSequence, Spannable, Appendable {
    Editable replace(int start, int end, CharSequence text, int from, int to);
    Editable replace(int start, int end, CharSequence text);
    Editable insert(int at, CharSequence text, int from, int to);
    Editable insert(int at, CharSequence text);
    Editable delete(int start, int end);
    @Override Editable append(CharSequence text);
    @Override Editable append(CharSequence text, int from, int to);
    @Override Editable append(char one);
    void clear();
    void clearSpans();
    void setFilters(InputFilter[] filters);
    InputFilter[] getFilters();

    class Factory {
        private static final Factory OWN = new Factory();
        public static Factory getInstance() { return OWN; }
        public Editable newEditable(CharSequence source) { return new SpannableStringBuilder(source); }
    }
}
