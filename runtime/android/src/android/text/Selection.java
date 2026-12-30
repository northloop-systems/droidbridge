package android.text;

/** Which part of a text is selected, or where the cursor is. Two marks in the text say so. */
public class Selection {
    public static final Object SELECTION_START = new NoCopySpan.Concrete();
    public static final Object SELECTION_END = new NoCopySpan.Concrete();

    private Selection() { }

    /** -1 without a selection. */
    public static final int getSelectionStart(CharSequence text) { return text instanceof Spanned ? ((Spanned) text).getSpanStart(SELECTION_START) : -1; }
    public static final int getSelectionEnd(CharSequence text) { return text instanceof Spanned ? ((Spanned) text).getSpanStart(SELECTION_END) : -1; }
    public static void setSelection(Spannable text, int start, int stop) {
        text.setSpan(SELECTION_START, start, start, Spanned.SPAN_POINT_POINT);
        text.setSpan(SELECTION_END, stop, stop, Spanned.SPAN_POINT_POINT);
    }
    public static final void setSelection(Spannable text, int at) { setSelection(text, at, at); }
    public static final void selectAll(Spannable text) { setSelection(text, 0, text.length()); }
    public static final void extendSelection(Spannable text, int to) { text.setSpan(SELECTION_END, to, to, Spanned.SPAN_POINT_POINT); }
    public static final void removeSelection(Spannable text) {
        text.removeSpan(SELECTION_START);
        text.removeSpan(SELECTION_END);
    }
}
