package ddb.runtime;

import ddb.assets.PipeAssetBackend;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.nio.file.Paths;

/** Starts an app from the files that the launcher made of it. */
public final class InstalledLauncher {
    private static final Path INPUT = Paths.get("/input");

    private InstalledLauncher() { }

    public static void main(String[] arguments) throws Exception {
        if (arguments.length != 2) throw new IllegalArgumentException("Usage: InstalledLauncher PACKAGE LIBRARY");
        Manifest manifest = Manifest.read(INPUT.resolve("AndroidManifest.dump"), INPUT.resolve("resources.dump"));
        if (!manifest.packageName.equals(arguments[0])) throw new SecurityException("the manifest is from another app");
        System.load(INPUT.resolve("libddb_live_jni.so").toString());
        System.err.println("DDB starting " + manifest.packageName + "/" + manifest.activityName);
        URL[] classes = {INPUT.resolve("guest.jar").toUri().toURL()};
        try (URLClassLoader app = new URLClassLoader(classes, InstalledLauncher.class.getClassLoader())) {
            NativeLoad.configure(app, arguments[1], INPUT.resolve("native-declarations.txt"));
            ManagedProcess.run(manifest, app, PipeAssetBackend.connectInherited(), activity -> activity.ddbRun());
            NativeLoad.requireLoaded();
            NativeBootstrap.finishInstalled();
        } finally {
            // So that Java itself tells what went wrong, and not a handler that the app left behind.
            Thread.setDefaultUncaughtExceptionHandler(null);
        }
        // The supervisor takes any output for a clean end.
        System.out.println("DDB_END");
    }
}
