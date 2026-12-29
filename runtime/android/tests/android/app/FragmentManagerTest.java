package android.app;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class FragmentManagerTest {
    private static final List<String> EVENTS = new ArrayList<>();
    private static Activity host;

    public static class Part extends Fragment {
        @Override public void onAttach(Context context) {
            super.onAttach(context);
            EVENTS.add("attach " + getTag());
        }
        @Override public void onCreate(Bundle state) { EVENTS.add("create"); }
        @Override public View onCreateView(LayoutInflater inflater, ViewGroup container, Bundle state) {
            Check.equal(host, inflater.getContext());
            EVENTS.add("view");
            return null;
        }
        @Override public void onActivityCreated(Bundle state) { EVENTS.add("activity"); }
        @Override public void onStart() { EVENTS.add("start"); }
        @Override public void onResume() { EVENTS.add("resume"); }
        @Override public void onPause() { EVENTS.add("pause"); }
        @Override public void onStop() { EVENTS.add("stop"); }
        @Override public void onDestroyView() { EVENTS.add("no view"); }
        @Override public void onDestroy() { EVENTS.add("destroy"); }
        @Override public void onDetach() { EVENTS.add("detach"); }
    }
    public static final class WithView extends Fragment {
        @Override public View onCreateView(LayoutInflater inflater, ViewGroup container, Bundle state) { return new View(host); }
    }
    static final class Private extends Fragment { }
    public final class Inner extends Fragment { }

    private static FragmentManager manager() {
        Application application = TestApp.start();
        host = new Activity();
        host.ddbAttach(application, application, new Intent());
        return host.getFragmentManager();
    }
    private static List<String> events() {
        List<String> all = new ArrayList<>(EVENTS);
        EVENTS.clear();
        return all;
    }

    static void followsTheActivity() {
        FragmentManager manager = manager();
        Part part = new Part();
        Check.that(!part.isAdded() && part.getActivity() == null && part.getContext() == null, "it is not in use");
        manager.beginTransaction().add(part, "one").commitNow();
        Check.equal(List.of("attach one"), events());
        manager.advance(FragmentManager.RESUMED);
        Check.equal(List.of("create", "view", "activity", "start", "resume"), events());
        Check.that(part.isAdded() && part.isResumed() && part.getActivity() == host && part.getFragmentManager() == manager, "it is in use");
        Check.equal(host.getResources(), part.getResources());
        Check.that(part.getView() == null && part.getId() == 0, "it shows nothing");
        // One that comes later catches up.
        manager.beginTransaction().add(0, new Part()).commitNow();
        Check.equal(List.of("attach null", "create", "view", "activity", "start", "resume"), events());
        manager.advance(FragmentManager.STARTED);
        Check.equal(List.of("pause", "pause"), events());
        manager.advance(FragmentManager.NONE);
        List<String> end = List.of("stop", "no view", "destroy", "detach");
        List<String> both = new ArrayList<>(end);
        both.addAll(end);
        Check.equal(both, events());
        Check.that(manager.isDestroyed() && !part.isAdded() && part.getTag() == null, "all are gone");
        Check.fails(IllegalStateException.class, "no longer usable", manager::getFragments);
        Check.fails(IllegalStateException.class, "not attached", part::getResources);
    }

    static void findsAndRemovesThem() {
        FragmentManager manager = manager();
        Part first = new Part(), second = new Part();
        manager.beginTransaction().add(first, "same").add(second, "same").commitNow();
        Check.equal(second, manager.findFragmentByTag("same"));
        Check.equal(List.of(first, second), manager.getFragments());
        Check.that(manager.findFragmentByTag(null) == null && manager.findFragmentByTag("x") == null && manager.findFragmentById(0) == null, "no other");
        manager.beginTransaction().remove(second).commitNow();
        Check.equal(first, manager.findFragmentByTag("same"));
        Check.fails(IllegalStateException.class, "was not added", () -> manager.beginTransaction().remove(second).commitNow());
        // It can come back, also at once.
        manager.beginTransaction().add(second, "again").remove(second).add(second, "end").commitNow();
        Check.equal("end", second.getTag());
    }

    static void commitWaitsForTheMainThread() {
        FragmentManager manager = manager();
        Part part = new Part();
        Check.equal(-1, manager.beginTransaction().add(part, "a").commit());
        manager.beginTransaction().remove(part).commit();
        Check.that(manager.getFragments().isEmpty() && EVENTS.isEmpty(), "nothing happened yet");
        Check.that(manager.executePendingTransactions(), "there was something to do");
        Check.equal(List.of("attach a", "detach"), events());
        Check.that(!manager.executePendingTransactions(), "and now there is not");
        manager.beginTransaction().add(part, "b").commit();
        new Handler(Looper.getMainLooper()).post(() -> {
            Check.equal(List.of("attach b"), events());
            throw new ArithmeticException("enough");
        });
        Check.fails(ArithmeticException.class, "enough", Looper::loop);
    }

    static void aTransactionIsAllOrNothing() {
        FragmentManager manager = manager();
        Part part = new Part();
        Check.fails(IllegalStateException.class, "already added", () -> manager.beginTransaction().add(part, "a").add(part, "b").commitNow());
        Check.that(manager.getFragments().isEmpty() && EVENTS.isEmpty(), "nothing happened");
        manager.beginTransaction().add(part, "a").commitNow();
        Activity other = new Activity();
        other.ddbAttach(host, host.getApplication(), new Intent());
        Check.fails(IllegalStateException.class, "already added", () -> other.getFragmentManager().beginTransaction().add(part, "c").commitNow());
        FragmentTransaction many = manager.beginTransaction();
        for (int i = 0; i < 128; i++) many.add(new Part(), null);
        Check.fails(IllegalStateException.class, "too many operations", () -> many.add(new Part(), null));
        Check.fails(IllegalStateException.class, "too many Fragments", many::commitNow);
        Check.fails(IllegalStateException.class, "already committed", many::commit);
    }

    static void aFailureIsTheEnd() {
        FragmentManager manager = manager();
        manager.advance(FragmentManager.RESUMED);
        Check.fails(UnsupportedOperationException.class, "cannot show anything", () -> manager.beginTransaction().add(new WithView(), "a").commitNow());
        Check.fails(IllegalStateException.class, "no longer usable", manager::beginTransaction);
    }

    public static final class Endless extends Fragment {
        @Override public void onAttach(Context context) { host.getFragmentManager().beginTransaction().add(new Endless(), null).commit(); }
    }
    public static final class Impatient extends Fragment {
        @Override public void onAttach(Context context) { host.getFragmentManager().executePendingTransactions(); }
    }
    public static final class Hasty extends Fragment {
        @Override public void onAttach(Context context) { host.getFragmentManager().beginTransaction().add(new Part(), null).commitNow(); }
    }
    public static final class Late extends Fragment {
        @Override public void onDestroy() { host.getFragmentManager().beginTransaction().add(new Part(), null).commit(); }
    }

    static void doesNotGoOnForever() {
        FragmentManager manager = manager();
        manager.beginTransaction().add(new Endless(), null).commit();
        Check.fails(IllegalStateException.class, "endless Fragment transactions", manager::executePendingTransactions);
    }
    static void doesNotRunInsideItself() {
        FragmentManager manager = manager();
        Check.fails(IllegalStateException.class, "already executing", () -> manager.beginTransaction().add(new Impatient(), null).commitNow());
    }
    static void doesNotCommitInsideItself() {
        FragmentManager manager = manager();
        Check.fails(IllegalStateException.class, "already executing", () -> manager.beginTransaction().add(new Hasty(), null).commitNow());
    }
    static void nothingIsAddedAtTheEnd() {
        FragmentManager manager = manager();
        manager.beginTransaction().add(new Late(), null).commitNow();
        manager.advance(FragmentManager.CREATED);
        Check.fails(IllegalStateException.class, "while the Activity is destroyed", () -> manager.advance(FragmentManager.NONE));
    }
    static void onlySoManyCanWait() {
        FragmentManager manager = manager();
        for (int i = 0; i < 128; i++) manager.beginTransaction().commit();
        Check.fails(IllegalStateException.class, "too many Fragment transactions", () -> manager.beginTransaction().commit());
        Check.that(manager.executePendingTransactions(), "those before are fine");
    }

    static void refusesWhatThereIsNot() {
        FragmentManager manager = manager();
        FragmentTransaction transaction = manager.beginTransaction();
        Check.fails(IllegalStateException.class, "must be public", () -> transaction.add(new Private(), null));
        Check.fails(IllegalStateException.class, "must be public", () -> transaction.add(new Part() { }, null));
        Check.fails(IllegalStateException.class, "must be public", () -> transaction.add(new FragmentManagerTest().new Inner(), null));
        Check.fails(NullPointerException.class, "fragment", () -> transaction.add(null, null));
        Check.fails(NullPointerException.class, "fragment", () -> transaction.remove(null));
        Check.fails(UnsupportedOperationException.class, "into views", () -> transaction.add(5, new Part()));
        Check.fails(UnsupportedOperationException.class, "into views", () -> transaction.replace(0, new Part()));
        Check.fails(UnsupportedOperationException.class, "into views", () -> transaction.replace(0, new Part(), "a"));
        Check.fails(UnsupportedOperationException.class, "back stack", () -> transaction.addToBackStack("a"));
        Check.fails(UnsupportedOperationException.class, "saved state", transaction::commitAllowingStateLoss);
        Check.fails(UnsupportedOperationException.class, "saved state", transaction::commitNowAllowingStateLoss);
        Throwable[] failure = {null};
        Thread other = new Thread(manager::beginTransaction);
        other.setUncaughtExceptionHandler((thread, thrown) -> failure[0] = thrown);
        other.start();
        Check.join(other);
        Check.that(failure[0].getMessage().contains("main thread"), "only the main thread: " + failure[0]);
    }

    static void argumentsAreSetBefore() {
        FragmentManager manager = manager();
        Fragment part = new Fragment();
        Bundle arguments = new Bundle();
        part.setArguments(arguments);
        Check.equal(arguments, part.getArguments());
        manager.beginTransaction().add(part, null).commitNow();
        manager.advance(FragmentManager.RESUMED);
        manager.advance(FragmentManager.CREATED);
        Check.fails(IllegalStateException.class, "already added", () -> part.setArguments(null));
        part.onSaveInstanceState(arguments);
        manager.advance(FragmentManager.NONE);
    }
}
