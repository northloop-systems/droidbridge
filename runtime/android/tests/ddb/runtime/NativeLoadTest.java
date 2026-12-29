package ddb.runtime;

import ddb.testing.Check;
import java.nio.file.NoSuchFileException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;

/** That it works is tested with the bridge itself, in runtime/bridge/host. */
final class NativeLoadTest {
    private static final ClassLoader APP = NativeLoadTest.class.getClassLoader();
    private static final Path NONE = Path.of("/does/not/exist");

    static void isOnlySetUpOnceAndRight() {
        for (String file : new String[] {null, "game.so", "libgame", "libga me.so", "lib.so"})
            Check.fails(IllegalArgumentException.class, "invalid or repeated", () -> NativeLoad.configure(APP, file, NONE));
        Check.fails(IllegalArgumentException.class, "invalid or repeated", () -> NativeLoad.configure(null, "libgame.so", NONE));
        Check.fails(IllegalArgumentException.class, "invalid or repeated", () -> NativeLoad.configure(APP, "libgame.so", null));
        NativeLoad.configure(APP, "libgame.so", NONE);
        Check.fails(IllegalArgumentException.class, "invalid or repeated", () -> NativeLoad.configure(APP, "libgame.so", NONE));
    }

    static void onlyTheAppsOwnLibraryCanBeLoaded() {
        Check.fails(UnsatisfiedLinkError.class, "by the app", () -> NativeLoad.loadLibrary("game"));
        NativeLoad.configure(APP, "libgame.so", NONE);
        Check.fails(UnsatisfiedLinkError.class, "no library other", () -> NativeLoad.loadLibrary("other"));
        Check.fails(UnsatisfiedLinkError.class, "no library game", () -> NativeLoad.load("game"));
        Check.fails(UnsatisfiedLinkError.class, "no library /tmp/libgame.so", () -> NativeLoad.load("/tmp/libgame.so"));
        Check.fails(IllegalStateException.class, "did not load", NativeLoad::requireLoaded);
    }

    static void someAreLoadedWithoutJava() {
        System.setProperty("ddb.skipLibraries", "one,two");
        NativeLoad.configure(APP, "libgame.so", NONE);
        NativeLoad.loadLibrary("one");
        NativeLoad.loadLibrary("two");
        Check.fails(UnsatisfiedLinkError.class, "no library one,two", () -> NativeLoad.loadLibrary("one,two"));
    }

    static void aFailureStays() {
        NativeLoad.configure(APP, "libgame.so", NONE);
        Check.that(Check.fails(UnsatisfiedLinkError.class, "/fixture/libgame.so", () -> NativeLoad.load("/fixture/libgame.so")).getCause()
                instanceof NoSuchFileException, "it has the reason");
        Check.fails(UnsatisfiedLinkError.class, "failed to", () -> NativeLoad.loadLibrary("game"));
        Check.fails(IllegalStateException.class, "did not load", NativeLoad::requireLoaded);
    }

    static void otherThreadsAndClassesCannotLoad() throws Exception {
        NativeLoad.configure(APP, "libgame.so", NONE);
        Throwable[] failure = {null};
        Thread other = new Thread(() -> NativeLoad.loadLibrary("game"));
        other.setUncaughtExceptionHandler((thread, thrown) -> failure[0] = thrown);
        other.start();
        Check.join(other);
        Check.that(failure[0] instanceof UnsatisfiedLinkError, "refused: " + failure[0]);
    }

    static void codeOfAnotherLoaderCannotLoad() throws Exception {
        try (URLClassLoader app = new URLClassLoader(new URL[0], APP)) {
            NativeLoad.configure(app, "libgame.so", NONE);
            Check.fails(UnsatisfiedLinkError.class, "by the app", () -> NativeLoad.loadLibrary("game"));
            Check.fails(UnsatisfiedLinkError.class, "by the app", () -> NativeLoad.load("/fixture/libgame.so"));
        }
    }

    static void theLauncherChecksWhatItIsGiven() {
        Check.fails(IllegalArgumentException.class, "Usage", () -> InstalledLauncher.main(new String[] {"a"}));
        Check.fails(NoSuchFileException.class, "/input/AndroidManifest.dump", () -> InstalledLauncher.main(new String[] {"a.b", "libgame.so"}));
    }
}
