package ddb.testing;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Properties;

/**
 * FOLDER [CLASSPATH ...]: runs the tests in FOLDER, which are the static methods without
 * parameters of the classes called ...Test. Each has its own copy of all classes, as many of
 * them can only be used once in a process, and as little stack as an app gets.
 */
public final class RunTests {
    private static final long STACK = 256 * 1024;
    private static final long LONGEST_MILLIS = 20_000;
    /** Only tests whose name contains this. */
    private static final String FILTER = System.getProperty("ddb.filter", "");

    private RunTests() { }

    public static void main(String[] arguments) throws Exception {
        List<URL> classes = new ArrayList<>();
        for (String path : arguments) classes.add(Path.of(path).toUri().toURL());
        URL[] path = classes.toArray(URL[]::new);
        int passed = 0;
        List<String> failed = new ArrayList<>();
        for (String type : tests(Path.of(arguments[0]))) {
            for (String method : methods(path, type)) {
                String name = type + "." + method;
                if (!name.contains(FILTER)) continue;
                Throwable failure = run(path, type, method);
                if (failure == null) {
                    passed++;
                    continue;
                }
                failed.add(name);
                System.out.println("FAILED " + name);
                failure.printStackTrace(System.out);
            }
        }
        System.out.println(passed + " Java tests passed, " + failed.size() + " failed " + failed);
        // A test that hangs would keep Java alive.
        System.exit(failed.isEmpty() && (passed > 0 || !FILTER.isEmpty()) ? 0 : 1);
    }

    private static List<String> tests(Path folder) throws IOException {
        try (var files = Files.walk(folder)) {
            return files.map(file -> folder.relativize(file).toString()).filter(file -> file.endsWith("Test.class"))
                    .map(file -> file.substring(0, file.length() - ".class".length()).replace('/', '.')).sorted().toList();
        }
    }

    private static List<String> methods(URL[] path, String type) throws Exception {
        try (URLClassLoader loader = new URLClassLoader(path, ClassLoader.getPlatformClassLoader())) {
            List<Method> all = new ArrayList<>(List.of(Class.forName(type, false, loader).getDeclaredMethods()));
            all.removeIf(method -> !Modifier.isStatic(method.getModifiers()) || Modifier.isPrivate(method.getModifiers())
                    || method.getParameterCount() != 0 || method.isSynthetic());
            all.sort(Comparator.comparing(Method::getName));
            return all.stream().map(Method::getName).toList();
        }
    }

    private static Throwable run(URL[] path, String type, String name) throws Exception {
        Properties before = (Properties) System.getProperties().clone();
        Throwable[] failure = {null};
        try (URLClassLoader loader = new URLClassLoader(path, ClassLoader.getPlatformClassLoader())) {
            Method method = Class.forName(type, true, loader).getDeclaredMethod(name);
            method.setAccessible(true);
            Thread test = new Thread(null, () -> {
                try {
                    method.invoke(null);
                } catch (InvocationTargetException thrown) {
                    failure[0] = thrown.getCause();
                } catch (Throwable other) {
                    failure[0] = other;
                }
            }, "test", STACK);
            test.setDaemon(true);
            test.setContextClassLoader(loader);
            test.start();
            test.join(LONGEST_MILLIS);
            if (test.isAlive()) {
                Throwable hangs = new AssertionError("the test hangs");
                hangs.setStackTrace(test.getStackTrace());
                return hangs;
            }
            return failure[0];
        } finally {
            System.setProperties(before);
            Thread.setDefaultUncaughtExceptionHandler(null);
        }
    }
}
