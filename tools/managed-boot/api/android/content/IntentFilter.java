package android.content;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Action-only filter for the explicitly local broadcast profile. */
public class IntentFilter {
    private final List<String> actions = new ArrayList<>();
    public IntentFilter() { }
    public IntentFilter(String action) { addAction(action); }
    public IntentFilter(IntentFilter source) { actions.addAll(Objects.requireNonNull(source).actions); }
    public final void addAction(String action) {
        Objects.requireNonNull(action);
        if (action.isEmpty() || action.length() > 256) throw new IllegalArgumentException("local broadcast action length");
        if (!actions.contains(action)) {
            if (actions.size() == 32) throw new IllegalStateException("local broadcast filter action limit");
            actions.add(action);
        }
    }
    public final int countActions() { return actions.size(); }
    public final String getAction(int index) { return actions.get(index); }
    public final boolean hasAction(String action) { return actions.contains(action); }
    public final void addCategory(String category) { throw unsupported(); }
    public final void addDataScheme(String scheme) { throw unsupported(); }
    public final void addDataType(String type) throws MalformedMimeTypeException { throw unsupported(); }
    public final void setPriority(int priority) { throw unsupported(); }
    private static UnsupportedOperationException unsupported() {
        return new UnsupportedOperationException("only ordinary local action filters supported");
    }
    public static class MalformedMimeTypeException extends Exception {
        private static final long serialVersionUID = 1L;
        public MalformedMimeTypeException(String message) { super(message); }
    }
}
