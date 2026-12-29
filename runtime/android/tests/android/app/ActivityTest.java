package android.app;

import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.window.OnBackInvokedCallback;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;

final class ActivityTest {
    private static final List<String> EVENTS = new ArrayList<>();

    /** Writes down which methods are called, also those that do nothing by themselves. */
    private static Application.ActivityLifecycleCallbacks listener(String name) {
        return (Application.ActivityLifecycleCallbacks) Proxy.newProxyInstance(ActivityTest.class.getClassLoader(),
                new Class<?>[] {Application.ActivityLifecycleCallbacks.class}, (proxy, method, arguments) -> switch (method.getName()) {
                    case "equals" -> proxy == arguments[0];
                    case "hashCode" -> name.hashCode();
                    default -> {
                        EVENTS.add(name + " " + method.getName().replace("onActivity", ""));
                        yield null;
                    }
                });
    }

    public static class Main extends Activity {
        SurfaceView view;
        Surface surface;
        @Override protected void onCreate(Bundle state) {
            super.onCreate(state);
            EVENTS.add("onCreate");
            view = new SurfaceView(this);
            setContentView(view);
            getFragmentManager().beginTransaction().add(new Follower(), "f").commit();
        }
        @Override protected void onPostResume() { EVENTS.add("onPostResume"); }
        @Override public void onWindowFocusChanged(boolean focused) {
            EVENTS.add("focused " + focused);
            surface = view.getHolder().getSurface();
            Check.that(surface.isValid() && !isFinishing(), "the window is there");
            Check.that(dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 1, 2)), "the Activity gets touches");
            // Ends its life at once, instead of after a long silence.
            Thread.currentThread().interrupt();
        }
        @Override public boolean onTouchEvent(MotionEvent event) { return event.getX() == 1; }
        @Override protected void onDestroy() {
            super.onDestroy();
            EVENTS.add("onDestroy");
        }
    }
    public static final class Follower extends Fragment {
        @Override public void onCreate(Bundle state) { EVENTS.add("fragment create"); }
        @Override public void onStart() { EVENTS.add("fragment start"); }
        @Override public void onResume() { EVENTS.add("fragment resume"); }
        @Override public void onPause() { EVENTS.add("fragment pause"); }
        @Override public void onStop() { EVENTS.add("fragment stop"); }
        @Override public void onDestroy() { EVENTS.add("fragment destroy"); }
    }

    private static <T extends Activity> T attached(T activity) {
        Application application = TestApp.start();
        activity.ddbAttach(application, application, new Intent(Intent.ACTION_MAIN));
        return activity;
    }

    static void livesOnce() {
        Main main = attached(new Main());
        main.getApplication().registerActivityLifecycleCallbacks(listener("app"));
        main.registerActivityLifecycleCallbacks(listener("own"));
        Thread.setDefaultUncaughtExceptionHandler((thread, failure) -> { });
        Check.that(main.isFinishing(), "it does not run yet");
        Check.fails(IllegalStateException.class, "interrupted while the main thread was lent out", main::ddbRun);
        Check.that(Thread.interrupted(), "by the interrupt");
        Check.equal(List.of(
                "app PreCreated", "own PreCreated", "app Created", "own Created", "onCreate", "fragment create", "app PostCreated", "own PostCreated",
                "app PreStarted", "own PreStarted", "app Started", "own Started", "fragment start", "app PostStarted", "own PostStarted",
                "app PreResumed", "own PreResumed", "app Resumed", "own Resumed", "fragment resume", "onPostResume", "app PostResumed", "own PostResumed",
                "focused true",
                "app PrePaused", "own PrePaused", "fragment pause", "app Paused", "own Paused", "app PostPaused", "own PostPaused",
                "app PreStopped", "own PreStopped", "fragment stop", "app Stopped", "own Stopped", "app PostStopped", "own PostStopped",
                "app PreDestroyed", "own PreDestroyed", "fragment destroy", "app Destroyed", "own Destroyed", "onDestroy", "app PostDestroyed", "own PostDestroyed"), EVENTS);
        Check.that(!main.surface.isValid() && !main.view.isAttachedToWindow() && main.isFinishing(), "nothing is left");
        Check.that(Thread.getDefaultUncaughtExceptionHandler() == null, "Java tells of failures itself");
        Check.that(!main.dispatchTouchEvent(new MotionEvent(MotionEvent.ACTION_DOWN, 1, 2)), "no more touches");
        Check.fails(IllegalStateException.class, "cannot be launched", main::ddbRun);
    }

    static void theWindowGoesEvenIfTheAppFails() {
        Main main = attached(new Main() {
            @Override protected void onPause() { throw new ArithmeticException("paused"); }
        });
        Check.fails(ArithmeticException.class, "paused", main::ddbRun);
        Check.that(Thread.interrupted() && !main.surface.isValid(), "its surface is gone");
        Check.that(!EVENTS.contains("onDestroy"), "an app that failed is not asked again");
    }

    static void listenersCanLeave() {
        Main main = attached(new Main());
        Application.ActivityLifecycleCallbacks app = listener("app"), own = listener("own");
        main.getApplication().registerActivityLifecycleCallbacks(app);
        main.registerActivityLifecycleCallbacks(own);
        main.onSaveInstanceState(new Bundle());
        main.getApplication().unregisterActivityLifecycleCallbacks(app);
        main.unregisterActivityLifecycleCallbacks(own);
        main.onSaveInstanceState(new Bundle());
        Check.equal(List.of("app SaveInstanceState", "own SaveInstanceState"), EVENTS);
        Check.fails(NullPointerException.class, "state", () -> main.onSaveInstanceState(null));
        Check.fails(NullPointerException.class, "callback", () -> main.getApplication().registerActivityLifecycleCallbacks(null));
    }

    /** Many listeners only have the methods that they must. */
    static void listenersNeedNotKnowAll() {
        Main main = attached(new Main());
        main.registerActivityLifecycleCallbacks(new Application.ActivityLifecycleCallbacks() {
            @Override public void onActivityCreated(Activity activity, Bundle state) { EVENTS.add("only created"); }
            @Override public void onActivityStarted(Activity activity) { }
            @Override public void onActivityResumed(Activity activity) { }
            @Override public void onActivityPaused(Activity activity) { }
            @Override public void onActivityStopped(Activity activity) { }
            @Override public void onActivitySaveInstanceState(Activity activity, Bundle state) { }
            @Override public void onActivityDestroyed(Activity activity) { }
        });
        Check.fails(IllegalStateException.class, "interrupted", main::ddbRun);
        Check.that(Thread.interrupted() && EVENTS.indexOf("only created") == 0, "it heard of what it knows");
    }

    static void theEnginesFailureEndsIt() {
        Activity plain = attached(new Activity());
        ArithmeticException reason = new ArithmeticException("in the engine");
        Thread engine = new Thread(() -> {
            Looper.prepare();
            new Handler().post(() -> { throw reason; });
            Looper.loop();
        }, "UnityMain");
        engine.setUncaughtExceptionHandler((thread, failure) -> { });
        engine.start();
        Check.equal(reason, Check.fails(IllegalStateException.class, "in the engine", plain::ddbRun).getCause());
        Check.join(engine);
        Check.that(plain.isFinishing(), "it ended");
    }

    static void listenersOnlyHearOfTheNextEvent() {
        Main main = attached(new Main());
        Application.ActivityLifecycleCallbacks late = listener("late");
        main.getApplication().registerActivityLifecycleCallbacks((Application.ActivityLifecycleCallbacks) Proxy.newProxyInstance(
                ActivityTest.class.getClassLoader(), new Class<?>[] {Application.ActivityLifecycleCallbacks.class}, (proxy, method, arguments) -> {
                    if (EVENTS.isEmpty()) main.registerActivityLifecycleCallbacks(late);
                    EVENTS.add(method.getName());
                    return null;
                }));
        main.onSaveInstanceState(new Bundle());
        Check.equal(List.of("onActivitySaveInstanceState"), EVENTS);
        main.onSaveInstanceState(new Bundle());
        Check.equal("late SaveInstanceState", EVENTS.get(2));
    }

    static void isOnlyAttachedOnceAndRight() {
        Activity early = new Activity();
        Intent intent = new Intent();
        Check.fails(IllegalStateException.class, "main thread", () -> early.ddbAttach(null, null, intent));
        Application application = TestApp.start();
        Check.fails(IllegalStateException.class, "cannot be launched", early::ddbRun);
        Check.fails(IllegalStateException.class, "not attached", early::getFragmentManager);
        Check.fails(IllegalStateException.class, "not attached", early::onStart);
        Check.fails(IllegalStateException.class, "cannot be attached", () -> early.ddbAttach(application, null, intent));
        Check.fails(IllegalStateException.class, "cannot be attached", () -> early.ddbAttach(application, application, null));
        early.ddbAttach(application, application, intent);
        Check.fails(IllegalStateException.class, "cannot be attached", () -> early.ddbAttach(application, application, intent));

        Activity stubborn = new Activity() {
            @Override protected void attachBaseContext(Context context) { super.attachBaseContext(TestApp.context()); }
        };
        Check.fails(IllegalStateException.class, "did not attach its context", () -> stubborn.ddbAttach(application, application, intent));
        Application other = new Application() {
            @Override protected void attachBaseContext(Context context) { super.attachBaseContext(TestApp.context()); }
        };
        Check.fails(IllegalStateException.class, "did not attach its context", () -> other.ddbAttach(application));
        Check.fails(IllegalStateException.class, "already attached", () -> application.ddbAttach(other));
    }

    static void answersTheApp() {
        Activity activity = attached(new Activity());
        WindowManager manager = activity.getWindowManager();
        Check.equal(manager, activity.getSystemService(Context.WINDOW_SERVICE));
        Check.that(activity.getSystemService(Context.AUDIO_SERVICE) != null, "the other services");
        Check.that(activity.requestWindowFeature(1) && !activity.requestWindowFeature(2), "there is no title, and nothing else");
        Check.equal(11, activity.getRequestedOrientation());
        Check.that(!activity.isInMultiWindowMode() && !activity.isInPictureInPictureMode(), "it has the whole window");
        Check.that(!activity.onTouchEvent(null) && !activity.dispatchTouchEvent(null), "nothing to do with touches");
        Intent next = new Intent();
        activity.setIntent(next);
        Check.equal(next, activity.getIntent());
        activity.addContentView(new View(activity), new ViewGroup.LayoutParams(1, 1));
        Check.equal(manager, activity.getWindow().getWindowManager());
        OnBackInvokedCallback back = () -> { };
        activity.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, back);
        activity.getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(back);
        activity.reportFullyDrawn();
        activity.onConfigurationChanged(activity.getResources().getConfiguration());
        Check.equal("test.app", activity.getPackageName());
    }
}
