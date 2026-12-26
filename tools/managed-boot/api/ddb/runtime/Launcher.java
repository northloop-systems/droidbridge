package ddb.runtime;

import android.app.Activity;
import ddb.assets.PipeAssetBackend;
import java.nio.file.Paths;

public final class Launcher {
    private static final String FIXTURE_COMPONENT = "org.northloop.ddb.fixture.BootActivity";
    private static final String FIXTURE_PACKAGE = "org.northloop.ddb.fixture";

    public static void main(String[] args) throws Exception {
        boolean interactive = args.length == 3 && "--interaction".equals(args[2]);
        if ((!interactive && args.length != 2) || !"/input/libddb_live_jni.so".equals(args[1])
                || !FIXTURE_COMPONENT.equals(args[0])) {
            throw new IllegalArgumentException("authored DDB fixture only");
        }
        StartupProfile profile = StartupProfile.read(Paths.get("/input/AndroidManifest.dump"), Paths.get("/input/resources.dump"));
        if (!FIXTURE_PACKAGE.equals(profile.packageName) || !FIXTURE_COMPONENT.equals(profile.activityName)) {
            throw new IllegalArgumentException("signed fixture does not match the admitted launcher");
        }
        System.load(args[1]);
        System.out.print(ManagedProcess.run(profile, Launcher.class.getClassLoader(),
                PipeAssetBackend.connectInherited(), interactive ? Activity::ddbDriveInteraction : Activity::ddbBootOnce));
    }

    private Launcher() { }
}
