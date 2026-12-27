package android.app;

import android.os.Handler;
import android.os.Looper;
import android.view.LayoutInflater;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Set;

/** Bounded main-thread, cold-launch Fragment manager. No restored state or visual containers. */
public class FragmentManager {
    private final Activity host;
    private final Handler handler;
    private final List<Fragment> active = new ArrayList<>();
    private final ArrayDeque<FragmentTransaction> pending = new ArrayDeque<>();
    private int state;
    private boolean executing, failed, destroyed, scheduled;
    FragmentManager(Activity host) { this.host = host; handler = new Handler(Looper.getMainLooper()); }
    void checkUsable() {
        if (Looper.myLooper() != Looper.getMainLooper()) throw new IllegalStateException("FragmentManager requires main Looper");
        if (failed || destroyed) throw new IllegalStateException("FragmentManager unavailable");
    }
    public FragmentTransaction beginTransaction() { checkUsable(); return new FragmentTransaction(this); }
    public Fragment findFragmentByTag(String tag) {
        checkUsable();
        if (tag == null) return null;
        for (int i = active.size() - 1; i >= 0; i--) if (tag.equals(active.get(i).tag)) return active.get(i);
        return null;
    }
    public Fragment findFragmentById(int id) { checkUsable(); return null; } // No visual containers in this profile.
    public List<Fragment> getFragments() {
        checkUsable();
        List<Fragment> added = new ArrayList<>();
        for (Fragment f : active) if (f.added) added.add(f);
        return Collections.unmodifiableList(added);
    }
    public boolean isDestroyed() { return destroyed; }
    void enqueue(FragmentTransaction transaction) {
        checkUsable();
        if (pending.size() >= 128) throw new IllegalStateException("Fragment pending transaction limit");
        pending.addLast(transaction);
        if (!scheduled) {
            scheduled = true;
            if (!handler.post(() -> { scheduled = false; if (!destroyed) executePendingTransactions(); })) {
                pending.removeLast(); scheduled = false;
                throw new IllegalStateException("Fragment queue unavailable");
            }
        }
    }
    public boolean executePendingTransactions() {
        checkUsable();
        if (executing) throw new IllegalStateException("recursive Fragment execution");
        boolean changed = !pending.isEmpty();
        for (int i = 0; !pending.isEmpty(); i++) {
            if (i == 128) { failed = true; throw new IllegalStateException("Fragment transaction drain limit"); }
            execute(pending.removeFirst());
        }
        return changed;
    }
    private void validate(FragmentTransaction transaction) {
        Set<Fragment> projected = Collections.newSetFromMap(new IdentityHashMap<Fragment, Boolean>());
        projected.addAll(active);
        for (FragmentTransaction.Operation op : transaction.operations) {
            Fragment f = op.fragment;
            if (op.add) {
                if ((f.manager != null && f.manager != this) || !projected.add(f) || projected.size() > 128)
                    throw new IllegalStateException("Fragment already added or manager limit");
            } else if (!projected.remove(f)) throw new IllegalStateException("Fragment not owned");
        }
    }
    void execute(FragmentTransaction transaction) {
        checkUsable();
        if (executing) throw new IllegalStateException("recursive Fragment execution");
        validate(transaction);
        executing = true;
        try {
            for (FragmentTransaction.Operation op : transaction.operations) {
                Fragment f = op.fragment;
                if (op.add) {
                    f.manager = this; f.host = host; f.tag = op.tag; f.added = true;
                    active.add(f); f.onAttach((android.content.Context)host);
                    move(f, state);
                } else {
                    f.added = false;
                    retire(f); active.removeIf(candidate -> candidate == f);
                }
            }
        } catch (RuntimeException | Error ex) { failed = true; throw ex; }
        finally { executing = false; }
    }
    void advance(int target) {
        checkUsable();
        executePendingTransactions();
        state = target;
        executing = true;
        try {
            for (Fragment f : new ArrayList<>(active)) {
                if (target == 0) retire(f); else move(f, target);
            }
            if (target == 0) { destroyed = true; active.clear(); if (!pending.isEmpty()) throw new IllegalStateException("Fragment transaction during destruction"); }
        } catch (RuntimeException | Error ex) { failed = true; throw ex; }
        finally { executing = false; }
        if (!destroyed) executePendingTransactions();
    }
    private void retire(Fragment f) {
        move(f, 0); f.onDetach(); f.host = null; f.manager = null; f.tag = null; f.added = false;
    }
    private void move(Fragment f, int target) {
        while (f.state < target) {
            switch (++f.state) {
                case 1: f.onCreate(null); break;
                case 2:
                    if (f.onCreateView(LayoutInflater.from(host), null, null) != null)
                        throw new UnsupportedOperationException("visual Fragment views unsupported");
                    f.onActivityCreated(null); break;
                case 3: f.onStart(); break;
                case 4: f.onResume(); break;
                default: throw new AssertionError("invalid Fragment state");
            }
        }
        while (f.state > target) {
            switch (f.state) {
                case 4: f.onPause(); break;
                case 3: f.onStop(); break;
                case 2: f.onDestroyView(); break;
                case 1: f.onDestroy(); break;
                default: throw new AssertionError("invalid Fragment state");
            }
            f.state--;
        }
    }
}
