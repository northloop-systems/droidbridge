package ddb.runtime;

import ddb.assets.PipeAssetBackend;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Paths;
import java.nio.file.Files;
import java.nio.charset.StandardCharsets;

/** Launch an externally admitted, managed-only developer package. */
public final class InstalledLauncher {
    private InstalledLauncher() { }

    public static void main(String[] args) throws Exception {
        boolean surfaceInteraction = args.length == 3 && "--installed-general-surface-interaction".equals(args[1]);
        boolean general = surfaceInteraction || args.length == 3 && ("--installed-general".equals(args[1]) || "--installed-general-surface".equals(args[1]) || "--installed-general-assets".equals(args[1]));
        boolean normalLoad = general || (args.length == 3 && "--installed-native-load".equals(args[1]));
        boolean nativeMode = normalLoad || (args.length == 2 && "--installed-native".equals(args[1]));
        if (args.length != 1 && !nativeMode) throw new IllegalArgumentException("expected admitted package");
        StartupProfile profile = StartupProfile.readInstalled(Paths.get("/input/AndroidManifest.dump"),
                Paths.get("/input/resources.dump"));
        if (!args[0].equals(profile.packageName))
            throw new SecurityException("admitted package does not match manifest");
        if (nativeMode) {
            if (!general) {
                String owner = new String(Files.readAllBytes(Paths.get("/input/native-owner.txt")), StandardCharsets.US_ASCII).trim();
                if (!profile.activityName.equals(owner)) throw new SecurityException("native declarations not on admitted launcher Activity: " + owner);
            }
            System.load("/input/libddb_live_jni.so");
        }
        System.err.println("DDB launch: " + profile.packageName + "/" + profile.activityName);
        try (URLClassLoader app = new URLClassLoader(
                new URL[] {Paths.get("/input/guest.jar").toUri().toURL()},
                InstalledLauncher.class.getClassLoader())) {
            if (general) NativeLoad.configureGeneral(app, args[2], Paths.get("/input/native-declarations.txt"));
            else if (normalLoad) NativeLoad.configure(app, profile.activityName, args[2]);
            String frame = ManagedProcess.run(profile, app, PipeAssetBackend.connectInherited(), activity -> {
                if (!activity.getClass().getName().equals(profile.activityName) || activity.getClass().getClassLoader() != app)
                    throw new SecurityException("factory returned a different Activity or classloader");
                if (nativeMode && !normalLoad) NativeBootstrap.prepareInstalled(activity);
                return surfaceInteraction ? activity.ddbDriveInteraction() : activity.ddbBootOnce();
            });
            if (normalLoad) NativeLoad.requireLoaded();
            if (nativeMode) NativeBootstrap.finishInstalled();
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
