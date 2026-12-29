package android.app;

import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Adds and removes Fragments, in order. They cannot be put into views, and there is no way back. */
public class FragmentTransaction {
    static final int MAX_WAITING = 128;
    private static final int MAX_OPERATIONS = 128;

    static final class Operation {
        final boolean add;
        final Fragment fragment;
        final String tag;

        Operation(boolean add, Fragment fragment, String tag) {
            this.add = add;
            this.fragment = Objects.requireNonNull(fragment, "fragment");
            this.tag = tag;
        }
    }

    final List<Operation> operations = new ArrayList<>();
    private final FragmentManager manager;
    private boolean committed;

    FragmentTransaction(FragmentManager manager) { this.manager = manager; }

    public FragmentTransaction add(Fragment fragment, String tag) {
        return append(new Operation(true, requireRestorable(fragment), tag));
    }
    public FragmentTransaction add(int container, Fragment fragment) { return add(container, fragment, null); }
    public FragmentTransaction add(int container, Fragment fragment, String tag) {
        if (container != 0) throw new UnsupportedOperationException("Fragments cannot be put into views");
        return add(fragment, tag);
    }
    public FragmentTransaction remove(Fragment fragment) { return append(new Operation(false, fragment, null)); }

    public int commit() {
        finish();
        manager.enqueue(this);
        return -1;
    }
    public void commitNow() {
        finish();
        manager.execute(this);
    }

    public FragmentTransaction replace(int container, Fragment fragment) { return replace(container, fragment, null); }
    public FragmentTransaction replace(int container, Fragment fragment, String tag) {
        throw new UnsupportedOperationException("Fragments cannot be put into views");
    }
    public FragmentTransaction addToBackStack(String name) { throw new UnsupportedOperationException("there is no Fragment back stack"); }
    public int commitAllowingStateLoss() { throw new UnsupportedOperationException("Fragments have no saved state"); }
    public void commitNowAllowingStateLoss() { throw new UnsupportedOperationException("Fragments have no saved state"); }

    /** Android could not create any other Fragment again by itself, and refuses it. */
    private static Fragment requireRestorable(Fragment fragment) {
        Class<?> type = Objects.requireNonNull(fragment, "fragment").getClass();
        if (type.isAnonymousClass() || !Modifier.isPublic(type.getModifiers())
                || (type.isMemberClass() && !Modifier.isStatic(type.getModifiers())))
            throw new IllegalStateException("Fragment class must be public, and static if nested");
        return fragment;
    }

    private FragmentTransaction append(Operation operation) {
        check();
        if (operations.size() >= MAX_OPERATIONS) throw new IllegalStateException("too many operations in one Fragment transaction");
        operations.add(operation);
        return this;
    }
    private void finish() {
        check();
        committed = true;
    }
    private void check() {
        manager.checkUsable();
        if (committed) throw new IllegalStateException("FragmentTransaction already committed");
    }
}
