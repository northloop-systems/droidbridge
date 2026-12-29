package ddb.runtime;

import android.app.Activity;
import android.app.AppComponentFactory;
import android.app.Application;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import ddb.testing.Check;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

import static ddb.runtime.Report.activity;
import static ddb.runtime.Report.app;
import static ddb.runtime.Report.appWith;
import static ddb.runtime.Report.provider;
import static ddb.runtime.Report.read;
import static ddb.runtime.Report.text;

final class ManagedProcessTest {
    private static final ClassLoader LOADER = ManagedProcessTest.class.getClassLoader();
    private static final String HERE = "ddb.runtime.ManagedProcessTest$";
    private static final List<String> EVENTS = new ArrayList<>();
    private static Runnable onCreate = () -> { };
    private static boolean providerStarts = true;

    public static final class App extends Application {
        public App() { EVENTS.add("new App"); }
        @Override protected void attachBaseContext(Context base) {
            super.attachBaseContext(base);
            EVENTS.add("attach App");
            new Handler().post(() -> EVENTS.add("posted by App"));
        }
        @Override public void onCreate() {
            EVENTS.add("create App");
            Check.equal(this, getApplicationContext());
            onCreate.run();
        }
    }
    public static final class Main extends Activity {
        public Main() { EVENTS.add("new Main"); }
    }
    public static final class Provider extends ContentProvider {
        @Override public boolean onCreate() {
            EVENTS.add("create Provider");
            return providerStarts;
        }
        @Override public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) { return null; }
        @Override public String getType(Uri uri) { return null; }
        @Override public Uri insert(Uri uri, ContentValues values) { return null; }
        @Override public int delete(Uri uri, String selection, String[] selectionArgs) { return 0; }
        @Override public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) { return 0; }
    }
    public static final class Factory extends AppComponentFactory {
        static ClassLoader other;
        @Override public ClassLoader instantiateClassLoader(ClassLoader loader, ApplicationInfo info) { return other != null ? other : loader; }
        @Override public Activity instantiateActivity(ClassLoader loader, String name, Intent intent)
                throws InstantiationException, IllegalAccessException, ClassNotFoundException {
            EVENTS.add("Factory for " + intent.getAction());
            return super.instantiateActivity(loader, name, intent);
        }
    }
    public static final class Broken extends Activity {
        public Broken() { throw new IllegalArgumentException("broken"); }
    }
    public static final class Hidden extends Activity {
        Hidden() { }
    }

    public static final class Receiver extends BroadcastReceiver {
        @Override public void onReceive(Context context, Intent intent) { }
    }
    public static final class Worker extends Service {
        @Override public IBinder onBind(Intent intent) { return null; }
    }
    static void theFactoryKnowsAllKinds() throws Exception {
        AppComponentFactory factory = new AppComponentFactory();
        Check.equal(LOADER, factory.instantiateClassLoader(LOADER, null));
        Check.that(factory.instantiateReceiver(LOADER, HERE + "Receiver", null) instanceof Receiver, "a receiver");
        Check.that(factory.instantiateService(LOADER, HERE + "Worker", null) instanceof Worker, "a service");
        Check.fails(InstantiationException.class, "wrong Android component type", () -> factory.instantiateService(LOADER, HERE + "Receiver", null));
    }

    private static Report application(String activity) {
        return new Report("application").android("name", text(HERE + "App")).android("appComponentFactory", text(HERE + "Factory"))
                .with(activity(activity.contains(".") ? activity : HERE + activity), provider(HERE + "Provider", "p"));
    }
    private static TestApp.Assets assets;
    private static void run(Report application, Consumer<Activity> life) throws Exception {
        System.setProperty("ddb.dataRoot", Files.createTempDirectory(Path.of(System.getProperty("ddb.testData")), "process").toRealPath() + "/data");
        assets = new TestApp.Assets();
        ManagedProcess.run(read(appWith(application)), LOADER, assets, life);
    }

    static void startsInAndroidsOrder() throws Exception {
        Context[] seen = {null};
        run(application("Main"), activity -> {
            EVENTS.add("life");
            seen[0] = activity;
            Check.that(ManagedProcess.ddbIsCurrentContext(activity), "the Activity is the app's context");
            Check.that(!ManagedProcess.ddbIsCurrentContext(activity.getApplication()) && !ManagedProcess.ddbIsCurrentContext(null), "and nothing else is");
            Check.that(ManagedProcess.ddbIsCurrentAssetManager(activity.getAssets()), "its assets");
            Check.that(!ManagedProcess.ddbIsCurrentAssetManager(null) && !ManagedProcess.ddbIsCurrentAssetManager(new AssetManager(new TestApp.Assets())), "and no others");
            Check.equal(HERE + "Main", activity.getIntent().getComponent().getClassName());
            Check.that(activity.getFilesDir().isDirectory() && activity.getCacheDir().isDirectory(), "its folders");
            try (FileOutputStream out = activity.openFileOutput("a", Context.MODE_PRIVATE)) {
                out.write(5);
            } catch (IOException failure) {
                throw new AssertionError(failure);
            }
            try (FileInputStream in = activity.openFileInput("a")) {
                Check.equal(5, in.read());
            } catch (IOException failure) {
                throw new AssertionError(failure);
            }
            java.io.File data = activity.getDataDir();
            Check.equal(data.toString(), activity.getApplicationInfo().dataDir);
            Check.equal("/fixture/base.apk", activity.getPackageCodePath());
            for (java.io.File folder : Arrays.asList(activity.getDir("d", 0), activity.getNoBackupFilesDir(), activity.getCodeCacheDir(), activity.getExternalFilesDir(null),
                    activity.getExternalFilesDir("Music"), activity.getExternalCacheDir(), activity.getObbDir(), activity.getExternalMediaDirs()[0], activity.getDatabasePath("x").getParentFile()))
                Check.that(folder.isDirectory() && folder.toPath().startsWith(data.toPath()), folder.toString());
            Check.that(activity.getExternalCacheDir().toPath().startsWith(android.os.Environment.getExternalStorageDirectory().toPath()), "the shared storage is its own");
            Check.equal("mounted", android.os.Environment.getExternalStorageState(activity.getObbDir()));
            Check.equal("unknown", android.os.Environment.getExternalStorageState(data));
            Check.equal(Arrays.asList("a"), Arrays.asList(activity.fileList()));
            Check.that(activity.deleteFile("a") && !activity.deleteFile("a") && activity.fileList().length == 0, "deleted once");
            Check.that(activity.getSharedPreferences("p", Context.MODE_PRIVATE).getAll().isEmpty(), "its preferences");
        });
        Check.equal(List.of("new App", "attach App", "create Provider", "create App", "Factory for android.intent.action.MAIN", "new Main", "posted by App", "life"), EVENTS);
        Check.that(assets.closed && !ManagedProcess.ddbIsCurrentContext(seen[0]), "nothing is left");
        Check.that(!ManagedProcess.ddbIsCurrentAssetManager(seen[0].getAssets()), "nor its assets");
    }

    private static <T extends Throwable> T fails(Class<T> type, String message, Report application) {
        T failure = Check.fails(type, message, () -> run(application, activity -> EVENTS.add("life")));
        Check.that(assets.closed && !EVENTS.contains("life"), "it is cleaned up");
        return failure;
    }
    static void aProviderThatSaysNoStopsNothing() throws Exception {
        providerStarts = false;
        run(application("Main"), activity -> EVENTS.add("life"));
        Check.that(EVENTS.contains("create Provider") && EVENTS.contains("life"), "the app still runs");
    }
    static void theFactoryKeepsTheClassLoader() {
        Factory.other = ClassLoader.getSystemClassLoader();
        fails(UnsupportedOperationException.class, "its own class loader", application("Main"));
    }
    static void classesMustBeThere() { fails(ClassNotFoundException.class, "a.None", application("a.None")); }
    static void classesMustBeOfTheRightKind() { fails(InstantiationException.class, "wrong Android component type", application("App")); }
    static void constructorsMustBePublic() { fails(InstantiationException.class, "no public", application("Hidden")); }
    static void aConstructorsFailureIsShown() {
        Check.equal("broken", fails(IllegalStateException.class, "constructor failed", application("Broken")).getCause().getMessage());
    }
    static void anAppsFailureIsShown() {
        onCreate = () -> { throw new ArithmeticException("in the app"); };
        fails(ArithmeticException.class, "in the app", application("Main"));
    }

    static void aFailureOfTheActivityIsShown() {
        Check.fails(ArithmeticException.class, "later", () -> run(application("Main"), activity -> { throw new ArithmeticException("later"); }));
        Check.that(assets.closed, "it is cleaned up");
    }

    static void onlyOneAtATime() {
        AppContext context = TestApp.context(read(app()));
        ManagedProcess.enter(context);
        Check.fails(IllegalStateException.class, "already runs", () -> ManagedProcess.enter(context));
        Check.that(!ManagedProcess.ddbIsCurrentContext(context), "there is no Activity yet");
        Check.that(Looper.getMainLooper() == null, "and no main thread");
    }
}
