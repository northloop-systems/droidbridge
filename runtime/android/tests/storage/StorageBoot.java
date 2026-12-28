package ddb.runtime;

import android.app.Activity;
import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;
import java.nio.file.Paths;

public final class StorageBoot {
    public static void main(String[] args) throws Exception {
        StartupProfile profile = StartupProfile.read(Paths.get(args[0]), Paths.get(args[1]));
        AssetBackend empty = new AssetBackend() {
            public AssetFile open(String name) throws FileNotFoundException { throw new FileNotFoundException(name); }
            public String[] list(String name) throws FileNotFoundException {
                if (!name.isEmpty()) throw new FileNotFoundException(name);
                return new String[0];
            }
            public void close() { }
        };
        ManagedProcess.run(profile, StorageBoot.class.getClassLoader(), empty, Activity::ddbBootOnce);
        try (AppStorage storage = new AppStorage(profile.packageName)) {
            int count = storage.getSharedPreferences("state", 0).getInt("launch", -1);
            if (count != Integer.parseInt(args[2])) throw new AssertionError("persisted launch " + count);
            System.out.println("Verified signed APK launch " + count);
        }
    }
}
