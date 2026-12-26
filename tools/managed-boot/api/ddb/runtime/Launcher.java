package ddb.runtime;

import ddb.assets.PipeAssetBackend;
import java.nio.file.Paths;

public final class Launcher {

    public static void main(String[] args) throws Exception {
        boolean interactive = args.length == 3 && "--interaction".equals(args[2]);
        if ((!interactive && args.length != 2) || !"/input/libddb_live_jni.so".equals(args[1])) {
            throw new IllegalArgumentException("authored DDB fixture only");
        }
        StartupProfile profile = StartupProfile.read(Paths.get("/input/AndroidManifest.dump"), Paths.get("/input/resources.dump"));
        if (!profile.activityName.equals(args[0])) {
            throw new IllegalArgumentException("signed fixture does not match the admitted launcher");
        }
        System.load(args[1]);
        System.out.print(ManagedProcess.run(profile, Launcher.class.getClassLoader(),
                PipeAssetBackend.connectInherited(), activity -> {
                    if (!activity.getClass().getName().equals(profile.activityName)
                            || activity.getClass().getClassLoader() != Launcher.class.getClassLoader()) {
                        throw new IllegalArgumentException("factory returned a different Activity");
                    }
                    NativeBootstrap.prepare(activity);
                    return interactive ? activity.ddbDriveInteraction() : activity.ddbBootOnce();
                }));
    }

    private Launcher() { }
}
