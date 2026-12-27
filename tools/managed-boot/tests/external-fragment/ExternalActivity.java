package org.northloop.external;

import android.app.Activity;
import android.app.Fragment;
import android.app.FragmentManager;
import android.app.FragmentTransaction;
import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Looper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;

@SuppressWarnings("deprecation")
public final class ExternalActivity extends Activity {
    private String mode;
    private final StringBuilder trace = new StringBuilder();
    private Probe permanent, temporary;
    private void check(boolean ok, String message) { if (!ok) throw new AssertionError(message + ": " + trace); }
    private void expect(Runnable work) {
        try { work.run(); throw new AssertionError("expected rejection"); } catch (IllegalStateException expected) { }
    }
    public static final class Probe extends Fragment {
        private String name;
        private ExternalActivity owner;
        public Probe() { }
        private void check(boolean ok, String message) { owner.check(ok, message); }
        private void mark(String event) {
            check(Looper.myLooper() == Looper.getMainLooper(), "Fragment main thread");
            check(getActivity()==owner && getContext()==owner && getFragmentManager()!=null, "Fragment host");
            boolean removed = "t".equals(name) && "PTWXE".contains(event);
            check(isAdded() != removed && getFragmentManager().getFragments().contains(this) != removed, "Fragment added membership while " + event);
            owner.trace.append(name).append(event).append(' ');
        }
        @Override public void onAttach(Context c) { super.onAttach(c); check(c==owner,"Context attach"); mark("A"); }
        @Override public void onAttach(Activity a) { super.onAttach(a); check(a==owner,"legacy attach"); mark("L"); }
        @Override public void onCreate(Bundle b) { check(b==null && "argument".equals(getArguments().getString("key")), "cold create arguments"); mark("C"); }
        @Override public View onCreateView(LayoutInflater i, ViewGroup g, Bundle b) {
            check(i.getContext()==owner && g==null && b==null,"headless view callback"); mark("V");
            return "visual".equals(owner.mode) ? new View(owner) : null;
        }
        @Override public void onActivityCreated(Bundle b) { check(b==null,"cold activity-created"); mark("D"); }
        @Override public void onStart() { mark("S"); }
        @Override public void onResume() { mark("R"); if ("error".equals(owner.mode)) throw new IllegalStateException("authored fragment callback failure"); }
        @Override public void onPause() { check(isResumed(), "Fragment still resumed during pause"); mark("P"); }
        @Override public void onStop() { check(!isResumed(), "Fragment no longer resumed during stop"); mark("T"); }
        @Override public void onDestroyView() { mark("W"); }
        @Override public void onDestroy() { mark("X"); }
        @Override public void onDetach() { mark("E"); if ("p".equals(name) && "destroy-error".equals(owner.mode)) throw new IllegalStateException("authored fragment late callback failure"); }
    }
    private Probe probe(String name) {
        Probe p=new Probe(); p.name=name; p.owner=this;
        Bundle b=new Bundle(); b.putString("key","argument"); p.setArguments(b); return p;
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        try { mode=getPackageManager().getApplicationInfo(getPackageName(),PackageManager.GET_META_DATA).metaData.getString("fragment-mode"); }
        catch (PackageManager.NameNotFoundException e) { throw new AssertionError(e); }
        FragmentManager manager=getFragmentManager();
        permanent=probe("p"); temporary=probe("t");
        FragmentTransaction transaction=manager.beginTransaction().add(permanent,"permanent");
        check(transaction.commit()==-1 && manager.findFragmentByTag("permanent")==null,"asynchronous commit");
        expect(transaction::commit);
        expect(() -> manager.beginTransaction().add(new Fragment() {}, "anonymous"));
        check(manager.executePendingTransactions() && !manager.executePendingTransactions(),"pending drain");
        check(manager.findFragmentByTag("permanent")==permanent && permanent.getTag().equals("permanent"),"tag lookup");
        expect(() -> manager.beginTransaction().add(permanent,"duplicate").commitNow());
        check(manager.getFragments().size()==1,"duplicate did not mutate");
        if ("duplicate".equals(mode)) manager.beginTransaction().add(permanent,"duplicate").commit();
        try { manager.beginTransaction().add(123,temporary); throw new AssertionError("container admitted"); }
        catch (UnsupportedOperationException expected) { }
        final Throwable[] workerFailure={null};
        Thread worker=new Thread(() -> { try { manager.beginTransaction(); } catch (Throwable t) { workerFailure[0]=t; } });
        worker.start(); try { worker.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        check(workerFailure[0] instanceof IllegalStateException,"foreign thread refused");
        setContentView(new View(this) { @Override protected void onDraw(Canvas canvas) {
            check(temporary.isResumed() && permanent.isResumed(), "resumed fragments owned");
            getFragmentManager().beginTransaction().remove(temporary).commitNow();
            check(!temporary.isAdded() && temporary.getActivity()==null && getFragmentManager().findFragmentByTag("temporary")==null,"removed fragment detached");
            canvas.drawColor(0xff112233);
        } });
    }
    @Override protected void onPostResume() {
        super.onPostResume();
        check(permanent.isResumed(), "Fragment resumed before Activity post-resume");
        getFragmentManager().beginTransaction().add(temporary,"temporary").commit();
        check(!temporary.isAdded() && getFragmentManager().executePendingTransactions() && temporary.isResumed(), "post-resume transaction catches up to host");
    }
    @Override protected void onPause() {
        check(!temporary.isAdded() && permanent.isAdded() && !permanent.isResumed(), "paused fragment state");
        super.onPause();
    }
    @Override protected void onDestroy() {
        super.onDestroy();
        check(getFragmentManager().isDestroyed() && permanent.getActivity()==null && !permanent.isAdded(),"permanent retired");
        check(trace.toString().equals("pL pA pC pV pD pS pR tL tA tC tV tD tS tR tP tT tW tX tE pP pT pW pX pE "),"actual ordered lifecycle");
        expect(() -> getFragmentManager().beginTransaction());
        System.err.println("DDB authored Fragment verified actual Lifecycle and ordered transactions");
    }
}
