package android.content;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/** Which intents a receiver wants. */
public class IntentFilter {
    public static final int SYSTEM_HIGH_PRIORITY = 1000;

    private final List<String> actions = new ArrayList<>();
    private final List<String> categories = new ArrayList<>();
    private final List<String> schemes = new ArrayList<>();
    private int priority;

    public IntentFilter() { }
    public IntentFilter(String action) { addAction(action); }
    public IntentFilter(IntentFilter like) {
        actions.addAll(like.actions);
        categories.addAll(like.categories);
        schemes.addAll(like.schemes);
        priority = like.priority;
    }

    private static void add(List<String> list, String value) {
        if (!list.contains(Objects.requireNonNull(value))) list.add(value);
    }
    private static Iterator<String> iterator(List<String> list) { return Collections.unmodifiableList(list).iterator(); }

    public final void addAction(String value) { add(actions, value); }
    public final int countActions() { return actions.size(); }
    public final String getAction(int at) { return actions.get(at); }
    public final boolean hasAction(String value) { return actions.contains(value); }
    public final Iterator<String> actionsIterator() { return iterator(actions); }

    public final void addCategory(String value) { add(categories, value); }
    public final int countCategories() { return categories.size(); }
    public final String getCategory(int at) { return categories.get(at); }
    public final boolean hasCategory(String value) { return categories.contains(value); }
    public final Iterator<String> categoriesIterator() { return iterator(categories); }

    public final void addDataScheme(String value) { add(schemes, value); }
    public final int countDataSchemes() { return schemes.size(); }
    public final String getDataScheme(int at) { return schemes.get(at); }
    public final boolean hasDataScheme(String value) { return schemes.contains(value); }
    public final Iterator<String> schemesIterator() { return iterator(schemes); }

    public final void setPriority(int value) { priority = value; }
    public final int getPriority() { return priority; }

    public boolean ddbMatches(Intent intent) {
        String scheme = intent.getScheme();
        return actions.contains(intent.getAction())
                && (intent.getCategories() == null || categories.containsAll(intent.getCategories()))
                && (scheme == null ? schemes.isEmpty() : schemes.contains(scheme));
    }

    @Override public String toString() { return "IntentFilter" + Arrays.asList(actions, categories, schemes); }
}
