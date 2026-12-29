package android.text;

/** May change what is typed. Null leaves it as it is. */
public interface InputFilter {
    CharSequence filter(CharSequence source, int start, int end, Spanned target, int from, int to);

    /** Lets only so many characters in. */
    class LengthFilter implements InputFilter {
        private final int most;
        public LengthFilter(int most) { this.most = most; }
        public int getMax() { return most; }
        @Override public CharSequence filter(CharSequence source, int start, int end, Spanned target, int from, int to) {
            int room = most - (target.length() - (to - from));
            if (room <= 0) return "";
            return room >= end - start ? null : source.subSequence(start, start + room);
        }
    }
    class AllCaps implements InputFilter {
        @Override public CharSequence filter(CharSequence source, int start, int end, Spanned target, int from, int to) {
            return source.subSequence(start, end).toString().toUpperCase(java.util.Locale.getDefault());
        }
    }
}
