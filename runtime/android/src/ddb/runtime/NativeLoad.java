package ddb.runtime;

import java.io.IOException;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.regex.Pattern;

/**
 * What the app's calls of System.loadLibrary and System.load were changed into. The ARM64 side
 * already has all of the app's libraries, so this only binds the native methods of its classes.
 */
public final class NativeLoad {
    /** Where the ARM64 side sees the app's libraries. */
    static final String LIBRARY_FOLDER = "/fixture";
    /** Libraries that the ARM64 side loads without Java, separated by commas. */
    private static final String SKIP_PROPERTY = "ddb.skipLibraries";
    private static final Pattern FILE = Pattern.compile("lib[A-Za-z0-9_]+\\.so");
    private static final StackWalker CALLER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);

    private enum State { READY, LOADING, LOADED, FAILED }

    private static volatile NativeLoad current;

    private final Thread owner = Thread.currentThread();
    private final ClassLoader app;
    private final String library;
    private final Path declarations;
    private State state = State.READY;

    private NativeLoad(ClassLoader app, String library, Path declarations) {
        this.app = app;
        this.library = library;
        this.declarations = declarations;
    }

    /** Before any class of the app runs. The current thread becomes the only one that may load. */
    static synchronized void configure(ClassLoader app, String file, Path declarations) {
        if (current != null || app == null || declarations == null || file == null || !FILE.matcher(file).matches())
            throw new IllegalArgumentException("invalid or repeated native library");
        current = new NativeLoad(app, file.substring(3, file.length() - 3), declarations);
    }

    static void requireLoaded() {
        NativeLoad load = current;
        if (load == null || load.owner != Thread.currentThread() || load.state != State.LOADED)
            throw new IllegalStateException("the app did not load its native library");
    }

    public static void loadLibrary(String name) {
        boolean skipped = Arrays.asList(System.getProperty(SKIP_PROPERTY, "").split(",")).contains(name);
        if (Calls.isUsed()) {
            if (!skipped) Libraries.load("lib" + name + ".so");
            return;
        }
        NativeLoad load = of(CALLER.getCallerClass());
        if (skipped) return;
        load.load(name, load.library);
    }

    public static void load(String path) {
        if (Calls.isUsed()) {
            // Some apps copy a library first, or look for it where Android would put it.
            Libraries.load(path.substring(path.lastIndexOf('/') + 1));
            return;
        }
        NativeLoad load = of(CALLER.getCallerClass());
        load.load(path, LIBRARY_FOLDER + "/lib" + load.library + ".so");
    }

    private static NativeLoad of(Class<?> caller) {
        NativeLoad load = current;
        if (load == null || caller.getClassLoader() != load.app || Thread.currentThread() != load.owner)
            throw new UnsatisfiedLinkError("libraries can only be loaded by the app, and on the main thread");
        return load;
    }

    private void load(String wanted, String own) {
        if (!own.equals(wanted)) throw new UnsatisfiedLinkError("the app has no library " + wanted);
        if (state == State.LOADED) return;
        if (state != State.READY) throw new UnsatisfiedLinkError(wanted + " is still being loaded, or failed to");
        state = State.LOADING;
        try {
            NativeBootstrap.prepareGeneral(app, declarations);
            state = State.LOADED;
        } catch (IOException | ReflectiveOperationException | RuntimeException | LinkageError failure) {
            UnsatisfiedLinkError error = new UnsatisfiedLinkError(wanted + ": " + failure.getMessage());
            error.initCause(failure);
            throw error;
        } finally {
            if (state == State.LOADING) state = State.FAILED;
        }
    }
}
