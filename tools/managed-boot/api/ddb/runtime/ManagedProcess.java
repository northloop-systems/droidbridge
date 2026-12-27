package ddb.runtime;

import android.app.Activity;
import android.app.AppComponentFactory;
import android.app.Application;
import android.content.ComponentName;
import android.content.BroadcastReceiver;
import android.content.IntentFilter;
import android.content.ContentProvider;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.ServiceConnection;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Resources;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import ddb.assets.AssetBackend;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;

/** Owns one admitted package's main thread, asset lifetime and startup transactions. */
final class ManagedProcess {
    private static final ThreadLocal<AssetManager> CURRENT_ASSETS = new ThreadLocal<>();
    private static final ThreadLocal<ProcessContext> CURRENT_CONTEXT = new ThreadLocal<>();
    static boolean ddbIsCurrentContext(Context candidate) {
        ProcessContext current = CURRENT_CONTEXT.get();
        return current != null && current.assets == CURRENT_ASSETS.get()
                && current.assets.ddbIsOpen() && candidate != null
                && (candidate == current || candidate == current.application || candidate == current.activity);
    }

    // JNI calls this exact trusted type on the managed owner thread. Same
    // Java class or a caller-supplied AssetBackend alone is not admission.
    static boolean ddbIsCurrentAssetManager(AssetManager candidate) {
        return candidate != null && candidate == CURRENT_ASSETS.get() && candidate.ddbIsOpen();
    }

    private ManagedProcess() { }

    @FunctionalInterface
    interface ActivityRun {
        String run(Activity activity);
    }

    static String run(StartupProfile profile, ClassLoader loader, AssetBackend backend, ActivityRun entry)
            throws ReflectiveOperationException {
        if (CURRENT_ASSETS.get() != null) throw new IllegalStateException("managed assets already owned");
        try (AssetManager assets = new AssetManager(backend);
             AppStorage storage = new AppStorage(profile.packageName)) {
            Objects.requireNonNull(entry, "activity runner");
            Looper.RuntimeMain main = Looper.prepareMainLooperForRuntime();
            Handler queue = new Handler(Looper.getMainLooper());
            Outcome result = new Outcome();
            CURRENT_ASSETS.set(assets);
            try {
                enqueue(queue, () -> {
                    final Activity activity;
                    try {
                        activity = start(profile, loader, assets, storage);
                    } catch (ReflectiveOperationException failure) {
                        throw new StartupFailure(failure);
                    }
                    // Startup can post work to the already-published main
                    // Looper; callbacks queued before Activity delivery run
                    // before the Activity's first lifecycle transaction.
                    enqueue(queue, () -> {
                        try {
                            result.frame = Objects.requireNonNull(entry.run(activity), "activity result");
                        } finally {
                            ProcessContext context = CURRENT_CONTEXT.get();
                            if (context != null) {
                                context.activity = null;
                                context.broadcasts.retire(activity);
                                context.services.retire(activity);
                            }
                        }
                        enqueue(queue, () -> {
                            ProcessContext context = CURRENT_CONTEXT.get();
                            if (context != null) { context.broadcasts.close(); context.services.close(); }
                            result.completed = true;
                            main.quit();
                        });
                    });
                });
                Looper.loop();
            } catch (StartupFailure failure) {
                throw (ReflectiveOperationException) failure.getCause();
            } finally {
                try {
                    ProcessContext context = CURRENT_CONTEXT.get();
                    if (context != null) {
                        if (context.broadcasts != null) context.broadcasts.close();
                        if (context.services != null) context.services.close();
                    }
                } finally {
                    CURRENT_ASSETS.remove();
                    CURRENT_CONTEXT.remove();
                    main.quit();
                }
            }
            if (!result.completed) throw new IllegalStateException("managed Activity did not finish");
            return result.frame;
        }
    }

    private static void enqueue(Handler handler, Runnable work) {
        if (!handler.post(work)) throw new IllegalStateException("managed main queue refused a transaction");
    }

    private static final class Outcome {
        String frame;
        boolean completed;
    }

    private static final class StartupFailure extends RuntimeException {
        private static final long serialVersionUID = 1L;
        StartupFailure(ReflectiveOperationException failure) { super(failure); }
    }

    private static Activity start(StartupProfile profile, ClassLoader loader, AssetManager assets, AppStorage storage) throws ReflectiveOperationException {
        Objects.requireNonNull(profile);
        Objects.requireNonNull(loader);
        ProcessContext context = new ProcessContext(profile, loader, Objects.requireNonNull(assets), storage);
        CURRENT_CONTEXT.set(context);
        AppComponentFactory factory = AppComponentFactory.ddbInstantiate(loader, profile.factoryName, AppComponentFactory.class);
        ClassLoader selected = factory.instantiateClassLoader(loader, context.getApplicationInfo());
        if (selected != loader) throw new UnsupportedOperationException("alternate Android app classloader");
        Application application = factory.instantiateApplication(loader, profile.applicationName);
        if (application == null) throw new IllegalStateException("application factory returned no Application");
        context.application = application;
        context.services = new LocalServices(profile, context, loader, factory);
        context.broadcasts = new LocalBroadcasts(profile, loader);
        application.ddbAttach(context);

        // Android creates local ContentProviders after attaching Application but
        // before its onCreate. A provider that cannot initialize is not skipped.
        for (StartupProfile.Provider declaration : profile.providers) {
            ContentProvider instance = factory.instantiateProvider(loader, declaration.name);
            if (instance == null) throw new IllegalStateException("provider factory returned no local provider");
            instance.attachInfo(context, context.packages.providerInfo(declaration, true));
            if (!instance.ddbCreated() || instance.getContext() != context) {
                throw new IllegalStateException("required local provider did not initialize: " + declaration.name);
            }
            context.liveProviders.put(declaration.name, instance);
        }
        application.onCreate();

        Intent intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
                .setComponent(new ComponentName(profile.packageName, profile.activityName));
        Activity activity = factory.instantiateActivity(loader, profile.activityName, intent);
        if (activity == null) throw new IllegalStateException("activity factory returned no Activity");
        activity.ddbAttach(context, application, intent, profile.requestedOrientation);
        context.activity = activity;
        return activity;
    }

    private static final class ProcessContext extends Context {
        final AppStorage storage;
        final StartupProfile profile;
        final ClassLoader loader;
        final AssetManager assets;
        final LocalPackageManager packages;
        final Map<String, ContentProvider> liveProviders = new LinkedHashMap<>();
        Application application;
        Activity activity;
        LocalServices services;
        LocalBroadcasts broadcasts;

        private void broadcastOwner(Context caller) {
            if (caller == null || (caller != application && caller != activity))
                throw new IllegalStateException("local broadcast owner not active");
        }
        @Override public Intent ddbRegisterReceiver(Context caller, BroadcastReceiver receiver, IntentFilter filter, String permission, Handler scheduler, int flags) {
            broadcastOwner(caller); return broadcasts.register(caller,receiver,filter,permission,scheduler,flags);
        }
        @Override public void ddbUnregisterReceiver(Context caller, BroadcastReceiver receiver) {
            broadcastOwner(caller); broadcasts.unregister(caller,receiver);
        }
        @Override public void ddbSendBroadcast(Context caller, Intent intent, String permission) {
            broadcastOwner(caller); broadcasts.send(intent,permission);
        }
        @Override public void ddbDispatchLocalBroadcasts(Context caller) {
            broadcastOwner(caller); broadcasts.drain();
        }

        private void serviceOwner(Context caller) {
            if (caller == null || (caller != application && caller != activity))
                throw new IllegalStateException("local service owner not active");
        }
        @Override public boolean ddbBindService(Context caller, Intent service, ServiceConnection connection, int flags) {
            serviceOwner(caller); return services.bind(caller, service, connection, flags);
        }
        @Override public void ddbUnbindService(Context caller, ServiceConnection connection) {
            serviceOwner(caller); services.unbind(caller, connection);
        }
        @Override public void ddbDispatchLocalServices(Context caller) {
            serviceOwner(caller); services.drain();
        }

        ProcessContext(StartupProfile profile, ClassLoader loader, AssetManager assets, AppStorage storage) {
            this.storage = storage;
            this.profile = profile;
            this.loader = loader;
            this.assets = assets;
            this.packages = new LocalPackageManager(profile);
        }

        @Override public File getFilesDir() {
            return storage.getFilesDir();
        }
        @Override public File getCacheDir() {
            return storage.getCacheDir();
        }
        @Override public FileInputStream openFileInput(String name) throws FileNotFoundException {
            return storage.openFileInput(name);
        }
        @Override public FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException {
            return storage.openFileOutput(name, mode);
        }
        @Override public SharedPreferences getSharedPreferences(String name, int mode) {
            return storage.getSharedPreferences(name, mode);
        }

        @Override public Context getApplicationContext() {
            if (application == null) throw new IllegalStateException("startup Application not yet attached");
            return application;
        }

        @Override public String getPackageName() { return profile.packageName; }
        @Override public ApplicationInfo getApplicationInfo() { return packages.appInfo(true); }
        @Override public ClassLoader getClassLoader() { return loader; }
        @Override public PackageManager getPackageManager() { return packages; }
        @Override public Resources getResources() { return profile.packageResources; }
        @Override public AssetManager getAssets() { return assets; }
    }
}
