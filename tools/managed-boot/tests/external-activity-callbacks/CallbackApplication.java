package org.northloop.external;

import android.app.Activity;
import android.app.Application;
import android.os.Bundle;
import android.os.Looper;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public final class CallbackApplication extends Application {
    final List<String> events = new ArrayList<>();
    String mode;
    ExternalActivity owner;
    final Listener secondGlobal = new Listener("H", this);
    @Override public void onCreate() {
        mode = getApplicationInfo().metaData.getString("callback-mode", "normal");
        registerActivityLifecycleCallbacks(new Listener("G", this));
    }
    static void require(boolean value, String text) { if (!value) throw new AssertionError(text); }
    void record(Activity activity, String listener, String phase) {
        require(Looper.myLooper()==Looper.getMainLooper() && activity.getApplication()==this, "wrong main scope");
        if (owner == null) owner=(ExternalActivity)activity;
        require(owner==activity, "wrong Activity instance");
        events.add(listener+phase);
    }
    void verify() {
        List<String> expected=Arrays.asList(
            "Gc-","Ac-","Bc-","Bc-","Wc-", "Gc","Ac","Bc","Wc", "Ac+","Bc+","Wc+","Gc+","Hc+",
            "Gs-","As-","Bs-","Ws-", "Gs","As","Bs","Ws", "As+","Bs+","Ws+","Gs+",
            "Gr-","Ar-","Br-","Wr-", "Gr","Ar","Br","Wr", "Ar+","Br+","Wr+","Gr+",
            "Gp-","Wp-","Bp-","Ap-", "Wp","Bp","Ap","Gp", "Wp+","Bp+","Ap+","Gp+",
            "Gt-","Wt-","Bt-","At-", "Wt","Bt","At","Gt", "Wt+","Bt+","At+","Gt+",
            "Gx-","Wx-","Bx-","Ax-", "Wx","Bx","Ax","Gx", "Wx+","Bx+","Ax+","Gx+");
        require(events.equals(expected),"unexpected callback order: "+events);
        System.err.println("DDB authored Activity callback ordering and instance isolation verified");
    }
    static final class Listener implements ActivityLifecycleCallbacks {
        final String name;
        final CallbackApplication app;
        Listener(String name, CallbackApplication app) { this.name=name; this.app=app; }
        private void event(Activity a, String phase) {
            CallbackApplication target=app != null ? app : (CallbackApplication)a.getApplication();
            target.record(a,name,phase);
            if (name.equals("G") && phase.equals("c-")) {
                // Application dispatch precedes the local snapshot. Register on a worker before local dispatch.
                Thread worker=new Thread(() -> a.registerActivityLifecycleCallbacks(new Listener("W",target)));
                worker.start(); try { worker.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
            }
            if (name.equals("A") && phase.equals("c-")) a.unregisterActivityLifecycleCallbacks(((ExternalActivity)a).duplicate);
            if (name.equals("A") && phase.equals("c+")) target.registerActivityLifecycleCallbacks(target.secondGlobal);
            if (name.equals("H") && phase.equals("c+")) target.unregisterActivityLifecycleCallbacks(this);
            if (name.equals("A") && phase.equals("s") && "error".equals(target.mode)) throw new IllegalStateException("authored Activity callback failure");
            if (name.equals("W") && phase.equals("x+") && "destroy-error".equals(target.mode)) throw new IllegalStateException("authored Activity late callback failure");
            if (name.equals("G") && phase.equals("x+")) target.verify();
        }
        private void cold(Bundle b) { require(b==null,"fabricated state"); }
        @Override public void onActivityPreCreated(Activity a, Bundle b) { cold(b); event(a,"c-"); }
        @Override public void onActivityCreated(Activity a, Bundle b) { cold(b); event(a,"c"); }
        @Override public void onActivityPostCreated(Activity a, Bundle b) { cold(b); event(a,"c+"); }
        @Override public void onActivityPreStarted(Activity a) { event(a,"s-"); }
        @Override public void onActivityStarted(Activity a) { event(a,"s"); }
        @Override public void onActivityPostStarted(Activity a) { event(a,"s+"); }
        @Override public void onActivityPreResumed(Activity a) { event(a,"r-"); }
        @Override public void onActivityResumed(Activity a) { event(a,"r"); }
        @Override public void onActivityPostResumed(Activity a) { event(a,"r+"); }
        @Override public void onActivityPrePaused(Activity a) { event(a,"p-"); }
        @Override public void onActivityPaused(Activity a) { event(a,"p"); }
        @Override public void onActivityPostPaused(Activity a) { event(a,"p+"); }
        @Override public void onActivityPreStopped(Activity a) { event(a,"t-"); }
        @Override public void onActivityStopped(Activity a) { event(a,"t"); }
        @Override public void onActivityPostStopped(Activity a) { event(a,"t+"); }
        @Override public void onActivitySaveInstanceState(Activity a, Bundle b) { throw new AssertionError("unexpected saved-state event"); }
        @Override public void onActivityPreDestroyed(Activity a) { event(a,"x-"); }
        @Override public void onActivityDestroyed(Activity a) { event(a,"x"); }
        @Override public void onActivityPostDestroyed(Activity a) { event(a,"x+"); }
    }
}
