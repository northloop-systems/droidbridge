package android.text;

/** Text of which parts are marked with objects, for example as a link. */
public interface Spanned extends CharSequence {
    int SPAN_POINT_MARK_MASK = 0x33;
    int SPAN_MARK_MARK = 0x11;
    int SPAN_INCLUSIVE_EXCLUSIVE = 0x11;
    int SPAN_MARK_POINT = 0x12;
    int SPAN_INCLUSIVE_INCLUSIVE = 0x12;
    int SPAN_POINT_MARK = 0x21;
    int SPAN_EXCLUSIVE_EXCLUSIVE = 0x21;
    int SPAN_POINT_POINT = 0x22;
    int SPAN_EXCLUSIVE_INCLUSIVE = 0x22;
    int SPAN_PARAGRAPH = 0x33;

    <T> T[] getSpans(int start, int end, Class<T> type);
    int getSpanStart(Object mark);
    int getSpanEnd(Object mark);
    int getSpanFlags(Object mark);
    int nextSpanTransition(int start, int limit, Class<?> type);
}
