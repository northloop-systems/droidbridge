package ddb.runtime;

import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

/** Has the app's classes, and knows where its libraries are, as Android's does. */
final class AppClassLoader extends URLClassLoader {
    AppClassLoader(URL classes, ClassLoader parent) { super(new URL[] {classes}, parent); }

    /** Engines ask for this to open a library themselves. */
    @Override public String findLibrary(String name) {
        Path file = Paths.get(NativeLoad.LIBRARY_FOLDER).resolve("lib" + name + ".so");
        return Files.isRegularFile(file) ? file.toString() : null;
    }
}
