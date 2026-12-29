package android.view;

import android.content.Context;
import java.util.Objects;

/** Only passed around. Views cannot be made from XML. */
public class LayoutInflater {
    private final Context context;

    protected LayoutInflater(Context context) { this.context = Objects.requireNonNull(context, "context"); }
    public static LayoutInflater from(Context context) { return new LayoutInflater(context); }

    public Context getContext() { return context; }
    public View inflate(int resource, ViewGroup root) { return inflate(resource, root, root != null); }
    public View inflate(int resource, ViewGroup root, boolean attachToRoot) {
        throw new UnsupportedOperationException("views cannot be made from XML");
    }
}
