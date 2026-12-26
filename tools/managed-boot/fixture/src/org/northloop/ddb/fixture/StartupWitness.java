package org.northloop.ddb.fixture;

import android.app.Activity;
import android.app.AppComponentFactory;
import android.app.Application;
import android.content.ComponentName;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.content.res.Resources;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/** Authored signed fixture callbacks, not bundled in the host compatibility layer. */
public final class StartupWitness {
    private static final String PACKAGE = "org.northloop.ddb.fixture";
    private static String witness = "";
    private static boolean mainCallbackRan;

    private static void require(boolean condition) {
        if (!condition) throw new IllegalStateException("incorrect managed startup dependency or order");
    }

    private static void stage(String expected, String marker) {
        require(Looper.getMainLooper() != null && Looper.myLooper() == Looper.getMainLooper());
        require(expected.equals(witness));
        witness += marker;
    }

    public static void activityOnCreate(Activity activity, Bundle savedState) {
        require(savedState == null && mainCallbackRan);
        stage("FPELAT", "B");
        require(activity.getApplication() == activity.getApplicationContext());
        require("ddb-authored-startup-v1".equals(activity.getString(R.string.startup_marker)));
        require(activity.getIntent().hasCategory(Intent.CATEGORY_LAUNCHER));
        try {
            readExpected(activity, "fixture/signed-split.txt", "ddb-signed-split-startup-v1\n");
            require(java.util.Arrays.equals(activity.getAssets().list(""), new String[]{"fixture"}));
            require(java.util.Arrays.equals(activity.getAssets().list("fixture"),
                    new String[]{"palette.rgb", "signed-split.txt"}));
        } catch (IOException error) {
            throw new IllegalStateException("signed split asset unavailable during Activity startup", error);
        }
        System.err.println("DDB signed startup read the split-only asset; main and worker Looper callbacks completed");
        checkLocalPackage(activity);
        System.err.println("DDB signed framework startup: factory, Application attach, ordered providers, Application onCreate, Activity onCreate with null saved state");
    }

    private static void checkLocalPackage(Activity activity) {
        PackageManager manager = activity.getPackageManager();
        try {
            PackageInfo pkg = manager.getPackageInfo(PACKAGE, PackageManager.PackageInfoFlags.of(PackageManager.GET_META_DATA));
            require(pkg.getLongVersionCode() == 0x200000001L && "1.0".equals(pkg.versionName));
            require("startup-app".equals(pkg.applicationInfo.metaData.getString("fixture.application")));
            require("DDB authored boot fixture".contentEquals(manager.getApplicationLabel(pkg.applicationInfo)));
            Intent launch = manager.getLaunchIntentForPackage(PACKAGE);
            require(launch.getComponent().equals(activity.getIntent().getComponent())
                    && (launch.getFlags() & Intent.FLAG_ACTIVITY_NEW_TASK) != 0);
            ActivityInfo info = manager.getActivityInfo(launch.getComponent(),
                    PackageManager.ComponentInfoFlags.of(PackageManager.GET_META_DATA));
            require(info.exported && "startup-activity".equals(info.metaData.getString("fixture.activity")));
            require(manager.resolveContentProvider(PACKAGE + ".early", 0).name.equals(EarlyProvider.class.getName()));
            require(manager.resolveContentProvider(PACKAGE + ".disabled", 0) == null);
            Resources resources = manager.getResourcesForApplication(pkg.applicationInfo);
            require(resources == activity.getResources());
            require(resources.getIdentifier("startup_app_alias", "string", PACKAGE) == R.string.startup_app_alias);
            require(resources.getResourceName(R.string.startup_app_alias).equals(PACKAGE + ":string/startup_app_alias"));
            require("ddb-authored-startup-v1".equals(resources.getString(R.string.startup_app_alias)));
            require(resources.getBoolean(R.bool.startup_bool_alias) && resources.getInteger(R.integer.startup_number) == -23);
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException("signed local package metadata not visible to Activity", e);
        }
        System.err.println("DDB signed local package metadata and scalar resources: passed");
    }

    public static final class Factory extends AppComponentFactory {
        @Override
        public ClassLoader instantiateClassLoader(ClassLoader loader, ApplicationInfo info) {
            stage("", "F");
            require(PACKAGE.equals(info.packageName));
            require(Factory.class.getName().equals(info.appComponentFactory));
            return super.instantiateClassLoader(loader, info);
        }

        @Override
        public Application instantiateApplication(ClassLoader loader, String name)
                throws InstantiationException, IllegalAccessException, ClassNotFoundException {
            require("F".equals(witness));
            return super.instantiateApplication(loader, name);
        }

        @Override
        public ContentProvider instantiateProvider(ClassLoader loader, String name)
                throws InstantiationException, IllegalAccessException, ClassNotFoundException {
            require("FP".equals(witness) || "FPE".equals(witness));
            return super.instantiateProvider(loader, name);
        }

        @Override
        public Activity instantiateActivity(ClassLoader loader, String name, Intent intent)
                throws InstantiationException, IllegalAccessException, ClassNotFoundException {
            stage("FPELA", "T");
            require(Intent.ACTION_MAIN.equals(intent.getAction()) && intent.hasCategory(Intent.CATEGORY_LAUNCHER));
            require(new ComponentName(PACKAGE, name).equals(intent.getComponent()));
            return super.instantiateActivity(loader, name, intent);
        }
    }

    public static final class FixtureApplication extends Application {
        @Override
        protected void attachBaseContext(Context context) {
            stage("F", "P");
            super.attachBaseContext(context);
        }

        @Override
        public void onCreate() {
            super.onCreate();
            stage("FPEL", "A");
            require(this == getApplicationContext() && PACKAGE.equals(getPackageName()));
            require(getAssets() != null);
            // Reject missing split before native registration; Activity also reads it.
            try { readExpected(this, "fixture/signed-split.txt", "ddb-signed-split-startup-v1\n"); }
            catch (IOException error) {
                throw new IllegalStateException("signed split asset unavailable during Activity startup", error);
            }
            Handler main = new Handler(Looper.getMainLooper());
            require(main.post(new Runnable() {
                @Override public void run() {
                    require(Looper.myLooper() == Looper.getMainLooper());
                    mainCallbackRan = true;
                }
            }));
            verifyWorkerAssetRead(this);
        }
    }

    private static void readExpected(Context context, String path, String expected) throws IOException {
        try (InputStream input = context.getAssets().open(path)) {
            byte[] wanted = expected.getBytes(StandardCharsets.US_ASCII);
            for (byte value : wanted) if (input.read() != (value & 255)) throw new IOException("unexpected signed asset byte");
            if (input.read() != -1) throw new IOException("unexpected trailing signed asset data");
        }
    }

    private static void verifyWorkerAssetRead(Context context) {
        HandlerThread worker = new HandlerThread("ddb-authored-asset-worker");
        worker.setDaemon(true);
        CountDownLatch done = new CountDownLatch(1);
        AtomicReference<Throwable> failure = new AtomicReference<>();
        worker.start();
        try {
            Looper loop = worker.getLooper();
            require(loop != null && loop != Looper.getMainLooper());
            require(new Handler(loop).post(new Runnable() {
                @Override public void run() {
                    try {
                        require(Looper.myLooper() == loop && Thread.currentThread() == worker);
                        readExpected(context, "fixture/palette.rgb", "d04020");
                    } catch (IOException | RuntimeException | Error problem) {
                        failure.set(problem);
                    } finally {
                        done.countDown();
                    }
                }
            }));
            if (!done.await(2, TimeUnit.SECONDS)) throw new IllegalStateException("fixture asset worker timed out");
            if (failure.get() != null) throw new IllegalStateException("fixture asset worker failed", failure.get());
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("fixture asset worker interrupted", error);
        } finally {
            worker.quitSafely();
            try {
                worker.join(2000);
            } catch (InterruptedException error) {
                Thread.currentThread().interrupt();
                throw new IllegalStateException("fixture asset worker shutdown interrupted", error);
            }
            require(!worker.isAlive());
        }
    }

    public static final class EarlyProvider extends LocalProvider {
        @Override
        public boolean onCreate() {
            stage("FP", "E");
            Context context = getContext();
            require(context != null && context.getApplicationContext() instanceof FixtureApplication);
            require("ddb-authored-startup-v1".equals(context.getString(R.string.startup_marker)));
            try {
                ComponentName self = new ComponentName(context, getClass());
                ProviderInfo plain = context.getPackageManager().getProviderInfo(self, 0);
                ProviderInfo info = context.getPackageManager().getProviderInfo(self, PackageManager.GET_META_DATA);
                require(plain.metaData == null && info.initOrder == 100);
                require((PACKAGE + ".early").equals(info.authority));
                require("ddb-authored-startup-v1".equals(info.metaData.getString("fixture.marker")));
                require(info.metaData.getInt("fixture.resource_id") == R.string.startup_marker);
                require(info.metaData.getInt("fixture.number", 0) == 29);
                require("startup-app".equals(info.applicationInfo.metaData.getString("fixture.application")));
                boolean enable = info.metaData.getBoolean("fixture.startup_ok");
                info.metaData.putBoolean("fixture.startup_ok", !enable);
                require(enable == context.getPackageManager().getProviderInfo(self, PackageManager.GET_META_DATA)
                        .metaData.getBoolean("fixture.startup_ok"));
                return enable;
            } catch (PackageManager.NameNotFoundException error) {
                throw new IllegalStateException("missing signed provider metadata", error);
            }
        }
    }

    public static final class LateProvider extends LocalProvider {
        @Override public boolean onCreate() { stage("FPE", "L"); return true; }
    }

    public static final class DisabledProvider extends LocalProvider {
        @Override public boolean onCreate() { throw new IllegalStateException("disabled provider was started"); }
    }

    public abstract static class LocalProvider extends ContentProvider {
        @Override public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) {
            throw new UnsupportedOperationException("fixture provider only supports startup");
        }
        @Override public String getType(Uri uri) { throw new UnsupportedOperationException("fixture provider only supports startup"); }
        @Override public Uri insert(Uri uri, ContentValues values) { throw new UnsupportedOperationException("fixture provider only supports startup"); }
        @Override public int delete(Uri uri, String selection, String[] args) { throw new UnsupportedOperationException("fixture provider only supports startup"); }
        @Override public int update(Uri uri, ContentValues values, String selection, String[] args) {
            throw new UnsupportedOperationException("fixture provider only supports startup");
        }
    }

    private StartupWitness() { }
}
