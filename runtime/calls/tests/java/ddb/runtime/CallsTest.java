package ddb.runtime;

import java.lang.reflect.InvocationTargetException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;

/** Starts the bridge and runs one check of app.Checks, whose native methods are in tests/app. */
public final class CallsTest {
    public static void main(String[] args) throws Throwable {
        ClassLoader app = new URLClassLoader(new URL[] {Path.of(args[1]).toUri().toURL()}, CallsTest.class.getClassLoader());
        Calls.start(app, args[0]);
        Libraries.configure(app, Path.of(args[3]));
        Path library = Path.of(args[2]);
        fails("libmissing.so", () -> Libraries.load("/nowhere", "libmissing.so"));
        fails("no library ../libapp.so", () -> Libraries.load("/nowhere", "../libapp.so"));
        // The second time does nothing.
        for (int i = 0; i < 2; i++) Libraries.load(library.getParent().toString(), library.getFileName().toString());
        Class<?> natives = Class.forName("app.Natives", false, app);
        natives.getField("memory").set(null, Calls.memory());
        try {
            Class.forName("app.Checks", true, app).getMethod(args[4]).invoke(null);
        } catch (InvocationTargetException failure) {
            throw failure.getCause();
        }
        System.out.println("good");
        System.exit(0);
    }

    private static void fails(String why, Runnable work) {
        try { work.run(); } catch (UnsatisfiedLinkError failure) {
            if (failure.getMessage().contains(why)) return;
            throw failure;
        }
        throw new AssertionError("it did not fail: " + why);
    }
}
