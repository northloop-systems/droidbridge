package android.app;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.view.LayoutInflater;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Set;

/** Moves an Activity's Fragments through their life. They cannot show anything, and nothing is restored. */
public class FragmentManager {
    /** How far a Fragment is, and how far the Activity lets it go. */
    static final int NONE = 0, CREATED = 1, ACTIVITY_CREATED = 2, STARTED = 3, RESUMED = 4;
    static final int MAX_FRAGMENTS = 128;

    private final Activity host;
    private final Handler handler;
    private final List<Fragment> active = new ArrayList<>();
    private final ArrayDeque<FragmentTransaction> pending = new ArrayDeque<>();
    private int state = NONE;
    private boolean executing;
    private boolean failed;
    private boolean destroyed;
    private boolean scheduled;

    FragmentManager(Activity host) {
        this.host = host;
        handler = new Handler(Looper.getMainLooper());
    }

    void checkUsable() {
        if (Looper.myLooper() != Looper.getMainLooper()) throw new IllegalStateException("FragmentManager requires the main thread");
        if (failed || destroyed) throw new IllegalStateException("FragmentManager is no longer usable");
    }

    public FragmentTransaction beginTransaction() {
        checkUsable();
        return new FragmentTransaction(this);
    }

    /** The one that was added last. */
    public Fragment findFragmentByTag(String tag) {
        checkUsable();
        if (tag == null) return null;
        for (int i = active.size() - 1; i >= 0; i--)
            if (tag.equals(active.get(i).tag)) return active.get(i);
        return null;
    }

    /** No Fragment has an ID, as that would be the view that it is in. */
    public Fragment findFragmentById(int id) {
        checkUsable();
        return null;
    }

    public List<Fragment> getFragments() {
        checkUsable();
        List<Fragment> added = new ArrayList<>();
        for (Fragment fragment : active) if (fragment.added) added.add(fragment);
        return Collections.unmodifiableList(added);
    }

    public boolean isDestroyed() { return destroyed; }

    void enqueue(FragmentTransaction transaction) {
        checkUsable();
        if (pending.size() >= FragmentTransaction.MAX_WAITING) throw new IllegalStateException("too many Fragment transactions");
        pending.addLast(transaction);
        if (scheduled) return;
        scheduled = handler.post(() -> {
            scheduled = false;
            if (!destroyed) executePendingTransactions();
        });
        if (!scheduled) {
            pending.removeLast();
            throw new IllegalStateException("the main thread takes no more work");
        }
    }

    public boolean executePendingTransactions() {
        checkUsable();
        if (executing) throw new IllegalStateException("FragmentManager is already executing transactions");
        boolean changed = !pending.isEmpty();
        // Each may add more, but not forever.
        for (int i = 0; !pending.isEmpty(); i++) {
            if (i == FragmentTransaction.MAX_WAITING) {
                failed = true;
                throw new IllegalStateException("endless Fragment transactions");
            }
            execute(pending.removeFirst());
        }
        return changed;
    }

    void execute(FragmentTransaction transaction) {
        checkUsable();
        if (executing) throw new IllegalStateException("FragmentManager is already executing transactions");
        validate(transaction);
        guarded(() -> {
            for (FragmentTransaction.Operation operation : transaction.operations) {
                if (operation.add) add(operation.fragment, operation.tag);
                else remove(operation.fragment);
            }
        });
    }

    /** All or nothing: what cannot be done is noticed before any of it is. */
    private void validate(FragmentTransaction transaction) {
        Set<Fragment> after = Collections.newSetFromMap(new IdentityHashMap<Fragment, Boolean>());
        after.addAll(active);
        for (FragmentTransaction.Operation operation : transaction.operations) {
            Fragment fragment = operation.fragment;
            if (operation.add) {
                if ((fragment.manager != null && fragment.manager != this) || !after.add(fragment))
                    throw new IllegalStateException("Fragment already added");
                if (after.size() > MAX_FRAGMENTS) throw new IllegalStateException("too many Fragments");
            } else if (!after.remove(fragment)) throw new IllegalStateException("Fragment was not added");
        }
    }

    /** After a Fragment failed, it is unknown how far the others are. */
    private void guarded(Runnable work) {
        executing = true;
        try {
            work.run();
        } catch (RuntimeException | Error failure) {
            failed = true;
            throw failure;
        } finally {
            executing = false;
        }
    }

    private void add(Fragment fragment, String tag) {
        fragment.manager = this;
        fragment.host = host;
        fragment.tag = tag;
        fragment.added = true;
        active.add(fragment);
        fragment.onAttach((Context) host);
        move(fragment, state);
    }

    private void remove(Fragment fragment) {
        fragment.added = false;
        retire(fragment);
        active.removeIf(candidate -> candidate == fragment);
    }

    private void retire(Fragment fragment) {
        move(fragment, NONE);
        fragment.onDetach();
        fragment.host = null;
        fragment.manager = null;
        fragment.tag = null;
        fragment.added = false;
    }

    /** The Activity got to this state, or is about to leave the one after it. */
    void advance(int target) {
        checkUsable();
        executePendingTransactions();
        state = target;
        guarded(() -> {
            for (Fragment fragment : new ArrayList<>(active)) {
                if (target == NONE) retire(fragment);
                else move(fragment, target);
            }
            if (target != NONE) return;
            destroyed = true;
            active.clear();
            if (!pending.isEmpty()) throw new IllegalStateException("Fragment transaction while the Activity is destroyed");
        });
        if (!destroyed) executePendingTransactions();
    }

    private void move(Fragment fragment, int target) {
        while (fragment.state < target) enter(fragment, ++fragment.state);
        while (fragment.state > target) {
            leave(fragment, fragment.state);
            fragment.state--;
        }
    }

    private void enter(Fragment fragment, int next) {
        switch (next) {
            case CREATED: fragment.onCreate(null); break;
            case ACTIVITY_CREATED:
                if (fragment.onCreateView(LayoutInflater.from(host), null, null) != null)
                    throw new UnsupportedOperationException("Fragments cannot show anything");
                fragment.onActivityCreated(null);
                break;
            case STARTED: fragment.onStart(); break;
            case RESUMED: fragment.onResume(); break;
            default: throw new AssertionError(next);
        }
    }

    private void leave(Fragment fragment, int current) {
        switch (current) {
            case RESUMED: fragment.onPause(); break;
            case STARTED: fragment.onStop(); break;
            case ACTIVITY_CREATED: fragment.onDestroyView(); break;
            case CREATED: fragment.onDestroy(); break;
            default: throw new AssertionError(current);
        }
    }
}
