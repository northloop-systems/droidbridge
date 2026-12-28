package ddb.runtime;

import java.io.IOException;
import java.nio.file.Path;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/** APK-owned legacy support library classes may not shadow parent definitions. */
final class BundledSupport {
    private BundledSupport() { }

    static void verify(Path jar, ClassLoader parent) throws IOException {
        try (JarFile input = new JarFile(jar.toFile())) {
            Enumeration<JarEntry> entries = input.entries();
            while (entries.hasMoreElements()) {
                String name = entries.nextElement().getName();
                if (!name.startsWith("android/support/") || !name.endsWith(".class")) continue;
                if (parent.getResource(name) != null) {
                    throw new SecurityException("bundled support class conflicts with parent: " + name);
                }
                // Also catch parent loaders that supply classes without resources.
                String binary = name.substring(0, name.length() - 6).replace('/', '.');
                try {
                    Class.forName(binary, false, parent);
                    throw new SecurityException("bundled support class conflicts with parent: " + name);
                } catch (ClassNotFoundException absent) {
                    // Parent has no definition; the ordinary parent-first app loader owns it.
                }
            }
        }
    }
}
