package ddb.runtime;

import android.app.Activity;
import android.app.AppComponentFactory;
import android.content.ComponentName;
import android.content.ContentProvider;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.AssetManager;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.provider.Settings;
import ddb.assets.AssetBackend;
import java.io.File;
import java.security.SecureRandom;
import java.util.Objects;
import java.util.function.Consumer;

/** Starts the app in the order that Android does, on the main thread, and takes everything away again at the end. */
final class ManagedProcess {
    /** The app that the current thread runs, which is only ever set for the main thread. */
    private static final ThreadLocal<AppContext> CURRENT = new ThreadLocal<>();

    private ManagedProcess() { }

    /** The bridge asks these two before it gives the ARM64 side the app's own Context or AssetManager for a Java object. */
    static boolean ddbIsCurrentContext(Context candidate) {
        AppContext current = CURRENT.get();
        return candidate != null && current != null && candidate == current.activity && current.getAssets().ddbIsOpen();
    }
    static boolean ddbIsCurrentAssetManager(AssetManager candidate) {
        AppContext current = CURRENT.get();
        return candidate != null && current != null && candidate == current.getAssets() && candidate.ddbIsOpen();
    }

    static void enter(AppContext context) {
        if (CURRENT.get() != null) throw new IllegalStateException("the app already runs");
        CURRENT.set(context);
    }

    static void run(Manifest manifest, ClassLoader loader, AssetBackend backend, Consumer<Activity> life)
            throws ReflectiveOperationException {
        Objects.requireNonNull(life, "life");
        try (AssetManager assets = new AssetManager(backend); AppStorage storage = new AppStorage(manifest.packageName)) {
            AppContext context = new AppContext(manifest, loader, assets, storage);
            Settings.Secure.ddbSetId(id(context));
            KeyVault.open(storage);
            Process.ddbSetName(manifest.packageName);
            Environment.ddbSetStorage(new File(context.getDataDir(), "external"));
            Looper.RuntimeMain main = Looper.prepareMainLooperForRuntime();
            Handler queue = new Handler(Looper.getMainLooper());
            boolean[] finished = {false};
            enter(context);
            try {
                // What the app posts while it starts comes before its Activity does.
                post(queue, () -> {
                    try {
                        start(manifest, context);
                    } catch (ReflectiveOperationException failure) {
                        throw new StartFailure(failure);
                    }
                    post(queue, () -> {
                        Libraries.settle();
                        try {
                            life.accept(context.activity);
                        } finally {
                            context.activity = null;
                        }
                        post(queue, () -> {
                            finished[0] = true;
                            main.quit();
                        });
                    });
                });
                Looper.loop();
            } catch (StartFailure failure) {
                throw failure.reason;
            } finally {
                CURRENT.remove();
                main.quit();
            }
            if (!finished[0]) throw new IllegalStateException("the app's Activity did not finish");
        }
    }

    /** A number that this app knows the computer by. It says nothing about the computer. */
    private static String id(AppContext context) {
        SharedPreferences own = context.getSharedPreferences("ddb", Context.MODE_PRIVATE);
        String known = own.getString("id", null);
        if (known != null) return known;
        String made = String.format("%016x", new SecureRandom().nextLong());
        own.edit().putString("id", made).apply();
        return made;
    }

    private static void post(Handler queue, Runnable work) {
        if (!queue.post(work)) throw new IllegalStateException("the main thread takes no more work");
    }

    /** Gets a checked exception through the Looper. */
    private static final class StartFailure extends RuntimeException {
        private static final long serialVersionUID = 1L;
        final ReflectiveOperationException reason;

        StartFailure(ReflectiveOperationException reason) {
            super(reason);
            this.reason = reason;
        }
    }

    private static void start(Manifest manifest, AppContext context) throws ReflectiveOperationException {
        ClassLoader loader = context.getClassLoader();
        AppComponentFactory factory = AppComponentFactory.ddbInstantiate(loader, manifest.factoryName, AppComponentFactory.class);
        if (factory.instantiateClassLoader(loader, context.getApplicationInfo()) != loader)
            throw new UnsupportedOperationException("the app wants its own class loader");
        context.application = Objects.requireNonNull(factory.instantiateApplication(loader, manifest.applicationName), "Application");
        context.application.ddbAttach(context);

        // Android starts the providers in between, and libraries rely on that.
        for (Manifest.Provider declared : manifest.providers) {
            ContentProvider provider = Objects.requireNonNull(factory.instantiateProvider(loader, declared.name), "provider");
            provider.attachInfo(context, context.packages.providerInfo(declared, true));
            if (provider.getContext() != context) throw new IllegalStateException("provider did not start: " + declared.name);
            context.providers.add(provider);
        }
        context.application.onCreate();

        Intent intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
                .setComponent(new ComponentName(manifest.packageName, manifest.activityName));
        Screens.setMaker(wanted -> {
            Activity activity = Objects.requireNonNull(factory.instantiateActivity(loader, wanted.getComponent().getClassName(), wanted), "Activity");
            activity.ddbAttach(context, context.application, wanted);
            return activity;
        });
        context.activity = Screens.make(intent);
    }
}
