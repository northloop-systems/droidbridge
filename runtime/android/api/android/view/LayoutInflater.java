package android.view;

import android.content.Context;

/** Carries the real host context to non-visual Fragment.onCreateView. XML inflation is unsupported. */
public class LayoutInflater {
    private final Context context;
    protected LayoutInflater(Context context) { this.context = java.util.Objects.requireNonNull(context); }
    public static LayoutInflater from(Context context) { return new LayoutInflater(context); }
    public Context getContext() { return context; }
    public View inflate(int resource, ViewGroup root) { throw new UnsupportedOperationException("XML layout inflation unsupported"); }
    public View inflate(int resource, ViewGroup root, boolean attachToRoot) { throw new UnsupportedOperationException("XML layout inflation unsupported"); }
}
