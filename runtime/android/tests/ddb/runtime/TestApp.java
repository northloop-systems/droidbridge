package ddb.runtime;

import android.app.Application;
import android.content.Context;
import android.content.res.AssetManager;
import android.os.Looper;
import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;

/** An app with nothing in it, for the tests of the classes that need one. */
public final class TestApp {
    private TestApp() { }

    /** Has one asset, which is empty. */
    public static final class Assets implements AssetBackend {
        public boolean closed;

        @Override public AssetFile open(String path) throws FileNotFoundException {
            if (!path.equals("empty")) throw new FileNotFoundException(path);
            return new AssetFile() {
                @Override public long length() { return 0; }
                @Override public int readAt(long offset, byte[] destination, int from, int count) { return -1; }
                @Override public void close() { }
            };
        }
        @Override public String[] list(String folder) { return new String[] {"empty"}; }
        @Override public void close() { closed = true; }
    }

    static AppContext context(Manifest manifest) {
        return new AppContext(manifest, TestApp.class.getClassLoader(), new AssetManager(new Assets()), null);
    }
    public static Context context() { return context(Report.read(Report.app())); }

    /** Makes this the main thread, with an app that is attached. */
    public static Application start() {
        Looper.prepareMainLooperForRuntime();
        AppContext context = context(Report.read(Report.app()));
        context.application = new Application();
        context.application.ddbAttach(context);
        return context.application;
    }
}
