package android.content.res;

/** Attributes of a theme, none of which are set. */
public final class TypedArray {
    TypedArray() { }

    public boolean getBoolean(int index, boolean fallback) { return fallback; }
    public void recycle() { }
}
