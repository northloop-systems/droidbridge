package org.northloop.external;

import android.app.Activity;
import android.app.Application;
import android.os.Bundle;
import android.os.Looper;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public final class LifecycleApplication extends Application {
    private final List<String> events = new ArrayList<>();
    private Activity owner;
    private String mode;
    private final Listener first = new Listener("A");
    private final Listener duplicate = new Listener("B");
    private final Listener worker = new Listener("W");
    private final Listener later = new Listener("D");

    void body(String stage) { events.add(stage); }
    private void check(Activity activity) {
        if (Looper.myLooper() != Looper.getMainLooper() || activity.getApplication() != this)
            throw new AssertionError("wrong lifecycle thread or owner");
        if (owner == null) owner=activity;
        if (owner != activity) throw new AssertionError("different lifecycle Activity");
    }
    @Override public void onCreate() {
        mode=getApplicationInfo().metaData.getString("lifecycle-mode", "normal");
        // Registration is thread-safe; duplicates remain separate entries.
        registerActivityLifecycleCallbacks(first);
        registerActivityLifecycleCallbacks(duplicate);
        registerActivityLifecycleCallbacks(duplicate);
        Thread thread = new Thread(() -> registerActivityLifecycleCallbacks(worker));
        thread.start();
        try { thread.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        try { registerActivityLifecycleCallbacks(null); throw new AssertionError("null callback accepted"); }
        catch (NullPointerException expected) { }
        unregisterActivityLifecycleCallbacks(later); // unregistered callback: no-op
    }

    private final class Listener implements ActivityLifecycleCallbacks {
        private final String name;
        Listener(String name) { this.name=name; }
        private void record(Activity a, String stage) { check(a); events.add(name + stage); }
        private void assertCold(Activity a, Bundle state) {
            check(a);
            if (state != null) throw new AssertionError("cold lifecycle had fake saved state");
        }
        @Override public void onActivityPreCreated(Activity a, Bundle state) {
            assertCold(a,state); if (this == first) record(a,"preC");
        }
        @Override public void onActivityCreated(Activity a, Bundle state) {
            assertCold(a,state); record(a,"C");
            if (this == first) {
                unregisterActivityLifecycleCallbacks(duplicate); // snapshot still includes both B entries
                registerActivityLifecycleCallbacks(later);
            }
        }
        @Override public void onActivityPostCreated(Activity a, Bundle state) {
            assertCold(a,state); record(a,"postC");
        }
        @Override public void onActivityStarted(Activity a) {
            record(a,"S");
            if (this == worker) unregisterActivityLifecycleCallbacks(worker);
            if (this == first && "error".equals(mode))
                throw new IllegalStateException("authored lifecycle callback failure");
        }
        @Override public void onActivityResumed(Activity a) { record(a,"R"); }
        @Override public void onActivityPostResumed(Activity a) { if (this == first) record(a,"postR"); }
        @Override public void onActivityPaused(Activity a) { record(a,"P"); }
        @Override public void onActivityStopped(Activity a) { record(a,"T"); }
        @Override public void onActivitySaveInstanceState(Activity a, Bundle state) {
            throw new AssertionError("unexpected saved-state callback");
        }
        @Override public void onActivityDestroyed(Activity a) { record(a,"X"); }
        @Override public void onActivityPostDestroyed(Activity a) {
            if (this != later) return;
            record(a,"postX");
            List<String> expected=Arrays.asList("ApreC","beforeC","AC","BC","BC","WC","afterC",
                "ApostC","BpostC","WpostC","DpostC",
                "beforeS","AS","BS","WS","DS","afterS",
                "AR","BR","DR","postResumeBody","ApostR",
                "AP","BP","DP","AT","BT","DT","beforeX","AX","BX","DX","afterX","DpostX");
            if (!events.equals(expected)) throw new AssertionError("lifecycle order: "+events);
            if ("destroy-error".equals(mode)) throw new IllegalStateException("authored late lifecycle callback failure");
            System.err.println("DDB authored lifecycle callbacks verified actual main thread, snapshots and duplicates");
        }
    }
}
