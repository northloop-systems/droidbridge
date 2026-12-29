package ddb.runtime;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/**
 * The app's Activities. The last one is the one in front. As in Android, starting and
 * ending one happens after whatever asked for it has returned.
 */
public final class Screens {
    /** Makes an Activity that has its context already. */
    interface Maker { Activity make(Intent intent) throws ReflectiveOperationException; }

    private static final List<Activity> OPEN = new ArrayList<>();
    private static Maker maker;

    private Screens() { }

    static void setMaker(Maker value) { maker = value; }

    static Activity make(Intent intent) throws ReflectiveOperationException { return maker.make(intent); }

    private static Activity front() { return OPEN.isEmpty() ? null : OPEN.get(OPEN.size() - 1); }

    /** Shows this one, and those that it leads to, until the last one has ended. */
    public static void run(Activity first) {
        OPEN.add(first);
        first.ddbTo(Activity.DDB_SHOWN);
        Looper.ddbLoopUntil(OPEN::isEmpty);
    }

    public static boolean canOpen(Intent intent) {
        return maker != null && intent.getComponent() != null;
    }

    /** {@code from} hears of the result if it gave a code that is not negative. */
    public static void open(Intent intent, Activity from, int code) {
        if (isWebPage(intent)) {
            offer(intent.getDataString());
            return;
        }
        if (!canOpen(intent)) throw new ActivityNotFoundException("No Activity found to handle " + intent);
        Intent own = new Intent(intent);
        new Handler(Looper.getMainLooper()).post(() -> openNow(own, from, code));
    }

    /** One that no Activity of the app is for. */
    static boolean isWebPage(Intent intent) {
        String scheme = intent.getScheme();
        return Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getComponent() == null && MainThread.hasLoop()
                && ("https".equalsIgnoreCase(scheme) || "http".equalsIgnoreCase(scheme));
    }
    /** The user decides if the browser opens it, since the app may ask for this at any time. */
    private static void offer(String page) {
        Questions.own().ask("Web page", Collections.singletonList("Close"), Arrays.asList("The app wants to show you this page:\n\n", "", page, page), pressed -> { });
    }

    private static void openNow(Intent intent, Activity from, int code) {
        Activity before = front();
        int again = Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP;
        if (before != null && (intent.getFlags() & again) != 0 && before.getComponentName().equals(intent.getComponent())) {
            before.ddbNewIntent(intent);
            return;
        }
        Activity next;
        try {
            next = maker.make(intent);
        } catch (ReflectiveOperationException | LinkageError broken) {
            throw new IllegalStateException("cannot start " + intent, broken);
        }
        if (before != null) before.ddbTo(Activity.DDB_STARTED);
        next.ddbSetCaller(from, code);
        OPEN.add(next);
        next.ddbTo(Activity.DDB_SHOWN);
        if (before != null && OPEN.contains(before) && next == front()) before.ddbTo(Activity.DDB_CREATED);
    }

    public static void close(Activity activity) {
        new Handler(Looper.getMainLooper()).post(() -> closeNow(activity));
    }

    private static void closeNow(Activity activity) {
        boolean front = activity == front();
        if (!OPEN.remove(activity)) return;
        if (front) activity.ddbTo(Activity.DDB_STARTED);
        activity.ddbTellCaller();
        Activity next = front();
        if (front && next != null) next.ddbTo(Activity.DDB_SHOWN);
        activity.ddbTo(Activity.DDB_NONE);
    }

    /** The window is closed, so all of them end, the one in front first. */
    static void closeAll() {
        List<Activity> all = new ArrayList<>(OPEN);
        Collections.reverse(all);
        OPEN.clear();
        for (Activity each : all) each.ddbTo(Activity.DDB_NONE);
    }
}
