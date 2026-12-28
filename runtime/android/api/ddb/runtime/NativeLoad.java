package ddb.runtime;

import java.nio.file.Path;
import java.io.IOException;

/**
 * Compatibility link target for exact translated calls to System.loadLibrary.
 * The configured process owns one admitted native entry, one app classloader,
 * and the main thread. No library search or host JVM native app load occurs.
 */
public final class NativeLoad {
    static final String GUEST_LIBRARY_DIR = "/fixture";
    private static final StackWalker CALLER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
    private static volatile Session session;

    private enum State { READY, LOADING, LOADED, FAILED }

    private static final class Session {
        final ClassLoader loader;
        final String activityName;
        final String libraryName;
        final Path declarations;
        final Thread owner = Thread.currentThread();
        State state = State.READY;

        Session(ClassLoader loader, String activityName, String libraryName, Path declarations) {
            this.loader = loader;
            this.activityName = activityName;
            this.libraryName = libraryName;
            this.declarations = declarations;
        }
    }

    private NativeLoad() { }

    // Called by InstalledLauncher after signature/manifest/ABI admission and
    // before constructing or initializing any app class.
    static synchronized void configure(ClassLoader appLoader, String activityName, String admittedBasename) {
        if (session != null || appLoader == null || activityName == null
                || admittedBasename == null || !admittedBasename.matches("lib[A-Za-z0-9_]+\\.so")) {
            throw new IllegalArgumentException("invalid or repeated installed native load configuration");
        }
        session = new Session(appLoader, activityName, admittedBasename.substring(3, admittedBasename.length() - 3), null);
    }

    static synchronized void configureGeneral(ClassLoader appLoader, String admittedBasename, Path inventory) {
        if (session != null || appLoader == null || inventory == null
                || admittedBasename == null || !admittedBasename.matches("lib[A-Za-z0-9_]+\\.so")) {
            throw new IllegalArgumentException("invalid or repeated multi-class native load configuration");
        }
        session = new Session(appLoader, null, admittedBasename.substring(3, admittedBasename.length() - 3), inventory);
    }

    /** Signature intentionally matches exactly the Android app's original call. */
    public static void loadLibrary(String name) {
        loadEntry(name, CALLER.getCallerClass(), false);
    }

    /** Compare the exact guest path. Never resolve a caller-supplied host path. */
    public static void load(String path) {
        loadEntry(path, CALLER.getCallerClass(), true);
    }

    private static void loadEntry(String name, Class<?> caller, boolean absolute) {
        Session current = session;
        if (current == null || caller.getClassLoader() != current.loader
                || Thread.currentThread() != current.owner) {
            throw new UnsatisfiedLinkError("library load outside admitted application thread/loader");
        }
        String expected = absolute ? GUEST_LIBRARY_DIR + "/lib" + current.libraryName + ".so" : current.libraryName;
        // Libraries that the launcher says the native side opens by itself.
        if (!absolute && java.util.Arrays.asList(System.getProperty("ddb.skipLibraries", "").split(",")).contains(name)) {
            System.err.println("Diagnostic only: skipping load of " + name);
            return;
        }
        System.err.println("Diagnostic native load: " + name);
        if (!expected.equals(name)) {
            throw new UnsatisfiedLinkError("library not present in the admitted native entry: " + name);
        }
        if (current.state == State.LOADED) return;
        if (current.state != State.READY) {
            throw new UnsatisfiedLinkError("recursive or previously failed admitted native load");
        }
        current.state = State.LOADING;
        try {
            // Resolving the Activity class for JNI_OnLoad must not execute
            // its initializer ahead of the Android Application lifecycle.
            if (current.declarations != null) {
                NativeBootstrap.prepareGeneral(current.loader, current.declarations);
            } else {
                Class<?> admitted = Class.forName(current.activityName, false, current.loader);
                if (admitted.getClassLoader() != current.loader)
                    throw new IllegalArgumentException("native declaration owner escaped app loader");
                NativeBootstrap.prepareInstalledClass(admitted);
            }
            current.state = State.LOADED;
        } catch (IOException | ReflectiveOperationException | RuntimeException | LinkageError failure) {
            failure.printStackTrace(System.err);
            current.state = State.FAILED;
            UnsatisfiedLinkError error = new UnsatisfiedLinkError("admitted native load failed: " + failure.getMessage());
            error.initCause(failure);
            throw error;
        } finally {
            // An uncaught fatal error is never a successful/idempotent load.
            if (current.state == State.LOADING) current.state = State.FAILED;
        }
    }

    static void requireLoaded() {
        Session current = session;
        if (current == null || current.owner != Thread.currentThread() || current.state != State.LOADED)
            throw new IllegalStateException("admitted application did not complete normal native library loading");
    }
}
