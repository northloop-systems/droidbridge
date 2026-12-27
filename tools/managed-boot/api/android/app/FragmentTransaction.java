package android.app;

import java.util.ArrayList;
import java.util.List;

/** Ordered in-process add/remove operations; no back stack or visual transitions. */
public class FragmentTransaction {
    static final class Operation {
        final boolean add;
        final Fragment fragment;
        final String tag;
        Operation(boolean add, Fragment fragment, String tag) {
            this.add = add; this.fragment = java.util.Objects.requireNonNull(fragment); this.tag = tag;
        }
    }
    final FragmentManager manager;
    final List<Operation> operations = new ArrayList<>();
    private boolean committed;
    FragmentTransaction(FragmentManager manager) { this.manager = manager; }
    private void check() {
        manager.checkUsable();
        if (committed) throw new IllegalStateException("FragmentTransaction already committed");
    }
    public FragmentTransaction add(Fragment fragment, String tag) {
        check();
        Class<?> type = java.util.Objects.requireNonNull(fragment).getClass();
        int modifiers = type.getModifiers();
        if (type.isAnonymousClass() || !java.lang.reflect.Modifier.isPublic(modifiers)
                || (type.isMemberClass() && !java.lang.reflect.Modifier.isStatic(modifiers))) {
            throw new IllegalStateException("Fragment class must be public and static if nested");
        }
        append(new Operation(true, fragment, tag));
        return this;
    }
    public FragmentTransaction add(int container, Fragment fragment) { return add(container, fragment, null); }
    public FragmentTransaction add(int container, Fragment fragment, String tag) {
        if (container != 0) throw new UnsupportedOperationException("visual Fragment containers unsupported");
        return add(fragment, tag);
    }
    public FragmentTransaction remove(Fragment fragment) {
        check(); append(new Operation(false, fragment, null)); return this;
    }
    private void append(Operation operation) {
        if (operations.size() >= 128) throw new IllegalStateException("Fragment transaction operation limit");
        operations.add(operation);
    }
    public int commit() { check(); committed = true; manager.enqueue(this); return -1; }
    public void commitNow() { check(); committed = true; manager.execute(this); }
    public FragmentTransaction addToBackStack(String name) { throw new UnsupportedOperationException("Fragment back stack unsupported"); }
    public FragmentTransaction replace(int container, Fragment fragment) { throw new UnsupportedOperationException("visual Fragment replacement unsupported"); }
    public FragmentTransaction replace(int container, Fragment fragment, String tag) { throw new UnsupportedOperationException("visual Fragment replacement unsupported"); }
    public int commitAllowingStateLoss() { throw new UnsupportedOperationException("Fragment state loss unsupported"); }
    public void commitNowAllowingStateLoss() { throw new UnsupportedOperationException("Fragment state loss unsupported"); }
}
