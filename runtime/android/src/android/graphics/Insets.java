package android.graphics;

/** How much is taken at each side. */
public final class Insets {
    public static final Insets NONE = new Insets(0, 0, 0, 0);

    public final int left;
    public final int top;
    public final int right;
    public final int bottom;

    private Insets(int left, int top, int right, int bottom) {
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
    }

    public static Insets of(int left, int top, int right, int bottom) {
        return (left | top | right | bottom) == 0 ? NONE : new Insets(left, top, right, bottom);
    }
    public static Insets of(Rect from) { return from == null ? NONE : of(from.left, from.top, from.right, from.bottom); }
    public static Insets max(Insets a, Insets b) {
        return of(Math.max(a.left, b.left), Math.max(a.top, b.top), Math.max(a.right, b.right), Math.max(a.bottom, b.bottom));
    }

    @Override public boolean equals(Object other) {
        if (!(other instanceof Insets)) return false;
        Insets same = (Insets) other;
        return left == same.left && top == same.top && right == same.right && bottom == same.bottom;
    }
    @Override public int hashCode() { return 31 * (31 * (31 * left + top) + right) + bottom; }
    @Override public String toString() { return "Insets{left=" + left + ", top=" + top + ", right=" + right + ", bottom=" + bottom + "}"; }
}
