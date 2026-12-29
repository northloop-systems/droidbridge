package android.text;

public interface Spannable extends Spanned {
    void setSpan(Object mark, int start, int end, int flags);
    void removeSpan(Object mark);

    class Factory {
        private static final Factory OWN = new Factory();
        public static Factory getInstance() { return OWN; }
        public Spannable newSpannable(CharSequence source) { return new SpannableString(source); }
    }
}
