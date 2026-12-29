package ddb.runtime;

import ddb.assets.PipeAssetBackend;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Paths;

/** Starts an app whose files the launcher prepared. */
public final class InstalledLauncher {
    private InstalledLauncher() { }

    public static void main(String[] args) throws Exception {
        if (args.length != 2) throw new IllegalArgumentException("Usage: InstalledLauncher PACKAGE LIBRARY");
        StartupProfile profile = StartupProfile.read(Paths.get("/input/AndroidManifest.dump"),
                Paths.get("/input/resources.dump"));
        if (!args[0].equals(profile.packageName))
            throw new SecurityException("admitted package does not match manifest");
        System.load("/input/libddb_live_jni.so");
        System.err.println("DDB launch: " + profile.packageName + "/" + profile.activityName);
        try (URLClassLoader app = new URLClassLoader(
                new URL[] {Paths.get("/input/guest.jar").toUri().toURL()},
                InstalledLauncher.class.getClassLoader())) {
            NativeLoad.configure(app, args[1], Paths.get("/input/native-declarations.txt"));
            String frame = ManagedProcess.run(profile, app, PipeAssetBackend.connectInherited(), activity -> {
                if (!activity.getClass().getName().equals(profile.activityName) || activity.getClass().getClassLoader() != app)
                    throw new SecurityException("factory returned a different Activity or classloader");
                return activity.ddbBootOnce();
            });
            NativeLoad.requireLoaded();
            NativeBootstrap.finishInstalled();
            System.out.print(frame);
        } catch (ClassNotFoundException | LinkageError missing) {
            missing.printStackTrace(System.err);
            System.err.println("DDB unsupported managed class/method/library: " + missing);
            throw missing;
        } catch (RuntimeException | Error error) {
            error.printStackTrace(System.err);
            throw error;
        }
    }
}
