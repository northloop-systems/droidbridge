package ddb.runtime;

import android.app.Activity;
import android.app.Application;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class ScreensTest {
    private static final List<String> EVENTS = new ArrayList<>();
    private static Runnable whenShown = () -> { };

    public static class Screen extends Activity {
        String name() { return getClass().getSimpleName(); }
        @Override protected void onCreate(Bundle state) { super.onCreate(state); EVENTS.add(name() + " create"); }
        @Override protected void onResume() { super.onResume(); EVENTS.add(name() + " resume"); }
        @Override protected void onPause() { super.onPause(); EVENTS.add(name() + " pause"); }
        @Override protected void onDestroy() { super.onDestroy(); EVENTS.add(name() + " destroy"); }
        @Override protected void onNewIntent(Intent intent) { EVENTS.add(name() + " again"); finish(); }
        @Override protected void onActivityResult(int code, int result, Intent data) {
            EVENTS.add(name() + " hears " + code + " " + result + " " + data.getAction());
            finish();
        }
    }
    public static final class First extends Screen { }
    public static final class Second extends Screen {
        @Override protected void onResume() {
            super.onResume();
            whenShown.run();
            setResult(RESULT_OK, new Intent("done"));
            finish();
        }
    }

    private static Activity start() throws ReflectiveOperationException {
        Application application = TestApp.start();
        Screens.setMaker(intent -> {
            Activity made = (Activity) Class.forName(intent.getComponent().getClassName()).getConstructor().newInstance();
            made.ddbAttach(application, application, intent);
            return made;
        });
        return Screens.make(new Intent(application, First.class));
    }

    static void oneScreenLeadsToAnother() throws ReflectiveOperationException {
        Activity first = start();
        new Handler(Looper.getMainLooper()).post(() -> {
            first.startActivityForResult(new Intent(first, Second.class), 7);
            EVENTS.add("asked");
        });
        Screens.run(first);
        Check.equal(List.of("First create", "First resume", "asked", "First pause", "Second create", "Second resume", "Second pause", "First hears 7 -1 done", "Second destroy",
                "First destroy"), EVENTS);
    }
    static void theSameScreenIsNotMadeAgain() throws ReflectiveOperationException {
        Activity first = start();
        new Handler(Looper.getMainLooper()).post(() -> first.startActivity(new Intent(first, First.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)));
        Screens.run(first);
        Check.equal(List.of("First create", "First resume", "First again", "First pause", "First destroy"), EVENTS);
    }
    static void theWindowClosesAll() throws ReflectiveOperationException {
        Activity first = start();
        whenShown = () -> new Handler(Looper.getMainLooper()).postAtFrontOfQueue(Screens::closeAll);
        new Handler(Looper.getMainLooper()).post(() -> first.startActivity(new Intent(first, Second.class)));
        Screens.run(first);
        Check.that(EVENTS.contains("First destroy") && EVENTS.contains("Second destroy"), "both ended");
    }
    static void thereAreNoOtherApps() throws ReflectiveOperationException {
        Activity first = start();
        Check.fails(ActivityNotFoundException.class, "No Activity found", () -> first.startActivity(new Intent("other")));
        Intent page = new Intent(Intent.ACTION_VIEW, Uri.parse("HTTPS://a.example"));
        for (Intent other : new Intent[] {new Intent(Intent.ACTION_VIEW), new Intent(Intent.ACTION_VIEW, Uri.parse("market://details")), new Intent("other", page.getData()), new Intent(page).setClassName("a", "b")})
            Check.that(!Screens.isWebPage(other), other.toString());
    }

    static void receiversHearWhatTheyWant() {
        Context context = TestApp.start();
        List<String> heard = new ArrayList<>();
        BroadcastReceiver receiver = new BroadcastReceiver() {
            @Override public void onReceive(Context where, Intent intent) { heard.add(intent.getAction()); }
        };
        BroadcastReceiver other = new BroadcastReceiver() {
            @Override public void onReceive(Context where, Intent intent) { heard.add("never"); }
        };
        Broadcasts.listen(context, null, new IntentFilter("a"), null);
        Broadcasts.listen(context, receiver, new IntentFilter("a"), null);
        Broadcasts.listen(context, other, new IntentFilter("a"), null);
        Broadcasts.send(new Intent("a"));
        Broadcasts.send(new Intent("b"));
        Check.equal(List.of(), heard);
        Broadcasts.stop(other);
        Check.fails(IllegalArgumentException.class, "not registered", () -> Broadcasts.stop(other));
        boolean[] done = {false};
        new Handler(Looper.getMainLooper()).post(() -> done[0] = true);
        Looper.ddbLoopUntil(() -> done[0]);
        Check.equal(List.of("a"), heard);
    }
}
