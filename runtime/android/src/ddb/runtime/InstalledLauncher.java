package ddb.runtime;

import ddb.assets.PipeAssetBackend;
import java.nio.file.Path;
import java.nio.file.Paths;

/** Starts an app from the files that the launcher made of it. */
public final class InstalledLauncher {
    private static final Path INPUT = Paths.get("/input");
    private static final Path WINDOW = Paths.get("/ddb-live");

    private InstalledLauncher() { }

    public static void main(String[] arguments) throws Exception {
        if (arguments.length != 2) throw new IllegalArgumentException("Usage: InstalledLauncher PACKAGE LIBRARY");
        Manifest manifest = Manifest.read(INPUT.resolve("AndroidManifest.dump"), INPUT.resolve("resources.dump"));
        if (!manifest.packageName.equals(arguments[0])) throw new SecurityException("the manifest is from another app");
        manifest.resources.ddbFiles(new AppFiles(INPUT.resolve("base.apk")));
        boolean calls = Boolean.getBoolean("ddb.calls");
        if (!calls) System.load(INPUT.resolve("libddb_live_jni.so").toString());
        System.err.println("DDB starting " + manifest.packageName + "/" + manifest.activityName);
        try (AppClassLoader app = new AppClassLoader(INPUT.resolve("guest.jar").toUri().toURL(), InstalledLauncher.class.getClassLoader())) {
            if (calls) {
                sayAndroid();
                Calls.start(app, INPUT.resolve("libddb_calls.so").toString());
                Libraries.configure(app, INPUT.resolve("native-methods.txt"));
                Patch.use(Patch.inside(WINDOW));
            } else {
                NativeLoad.configure(app, arguments[1], INPUT.resolve("native-declarations.txt"));
            }
            ManagedProcess.run(manifest, app, PipeAssetBackend.connectInherited(), activity -> {
                if (calls) Input.start(WINDOW.resolve("input"));
                activity.ddbRun();
            });
            if (!calls) {
                NativeLoad.requireLoaded();
                NativeBootstrap.finishInstalled();
            }
        } catch (Throwable failure) {
            // Threads of the app would keep Java running.
            if (!calls) throw failure;
            System.err.print("Exception in thread \"main\" ");
            failure.printStackTrace();
            System.exit(1);
        } finally {
            // So that Java itself tells what went wrong, and not a handler that the app left behind.
            Thread.setDefaultUncaughtExceptionHandler(null);
        }
        // The supervisor takes any output for a clean end.
        System.out.println("DDB_END");
        // Threads of the app would keep Java running.
        if (calls) System.exit(0);
    }

    /** Libraries that are made for more than Android look here for where they run. */
    private static void sayAndroid() {
        System.setProperty("java.vm.name", "Dalvik");
        System.setProperty("java.vm.version", "2.1.0");
        System.setProperty("java.vm.vendor", "The Android Project");
        System.setProperty("java.vendor", "The Android Project");
        System.setProperty("java.runtime.name", "Android Runtime");
        System.setProperty("java.specification.vendor", "The Android Project");
        System.setProperty("os.arch", "aarch64");
    }
}
