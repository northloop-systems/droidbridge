package android.text;

import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.List;

/** The marked parts of a text. */
final class Marks {
    private static final class Mark {
        final Object what;
        int start;
        int end;
        int flags;
        Mark(Object what) { this.what = what; }
    }

    private final List<Mark> all = new ArrayList<>();

    void copy(CharSequence from, int start, int end) { copy(from, start, end, 0); }
    /** Those between {@code start} and {@code end} of another text, which begins at {@code at} here. */
    void copy(CharSequence from, int start, int end, int at) {
        if (!(from instanceof Spanned)) return;
        Spanned marked = (Spanned) from;
        for (Object what : marked.getSpans(start, end, Object.class)) {
            if (what instanceof NoCopySpan || find(what) != null) continue;
            set(what, at + Math.max(start, marked.getSpanStart(what)) - start, at + Math.min(end, marked.getSpanEnd(what)) - start, marked.getSpanFlags(what));
        }
    }

    private Mark find(Object what) {
        for (Mark each : all) if (each.what == what) return each;
        return null;
    }
    void set(Object what, int start, int end, int flags) {
        if (start < 0 || end < start) throw new IndexOutOfBoundsException("span from " + start + " to " + end);
        Mark mark = find(what);
        if (mark == null) all.add(mark = new Mark(what));
        mark.start = start;
        mark.end = end;
        mark.flags = flags;
    }
    void remove(Object what) { all.remove(find(what)); }
    void clear() { all.clear(); }

    int start(Object what) { return find(what) == null ? -1 : find(what).start; }
    int end(Object what) { return find(what) == null ? -1 : find(what).end; }
    int flags(Object what) { return find(what) == null ? 0 : find(what).flags; }

    @SuppressWarnings("unchecked") // It is an array of what was asked for.
    <T> T[] get(int start, int end, Class<T> type) {
        List<Object> found = new ArrayList<>();
        for (Mark each : all) {
            boolean touches = each.start <= end && each.end >= start;
            boolean onlyTouches = each.start != each.end && start != end && (each.start == end || each.end == start);
            if (touches && !onlyTouches && (type == null || type.isInstance(each.what))) found.add(each.what);
        }
        return found.toArray((T[]) Array.newInstance(type == null ? Object.class : type, 0));
    }
    int next(int start, int limit, Class<?> type) {
        int next = limit;
        for (Mark each : all) {
            if (type != null && !type.isInstance(each.what)) continue;
            if (each.start > start && each.start < next) next = each.start;
            if (each.end > start && each.end < next) next = each.end;
        }
        return next;
    }

    /** {@code count} characters take the place of those from {@code from} to {@code to}. */
    void replaced(int from, int to, int count) {
        all.removeIf(each -> each.start != each.end && each.start >= from && each.end <= to && from != to && each.flags == Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        for (Mark each : all) {
            boolean grows = each.flags == Spanned.SPAN_INCLUSIVE_INCLUSIVE || each.flags == Spanned.SPAN_EXCLUSIVE_INCLUSIVE;
            boolean leads = each.flags == Spanned.SPAN_INCLUSIVE_INCLUSIVE || each.flags == Spanned.SPAN_INCLUSIVE_EXCLUSIVE;
            each.start = moved(each.start, from, to, count, !leads);
            each.end = Math.max(each.start, moved(each.end, from, to, count, grows));
        }
    }
    private static int moved(int at, int from, int to, int count, boolean after) {
        if (at < from || at == from && !after) return at;
        return at >= to ? at + count - (to - from) : from + (after ? count : 0);
    }
}
