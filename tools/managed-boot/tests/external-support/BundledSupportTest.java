package ddb.runtime;

import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Paths;

public final class BundledSupportTest {
    public static void main(String[] args) throws Exception {
        java.nio.file.Path jar = Paths.get(args[0]);
        ClassLoader clean = BundledSupportTest.class.getClassLoader();
        BundledSupport.verify(jar, clean);
        try (URLClassLoader parent = new URLClassLoader(new URL[] { jar.toUri().toURL() }, clean)) {
            try {
                BundledSupport.verify(jar, parent);
                throw new AssertionError("parent-owned support class was admitted");
            } catch (SecurityException expected) {
                if (!expected.getMessage().contains("bundled support class conflicts with parent")) throw expected;
            }
        }
        java.nio.file.Path hiddenJar = Paths.get(args[1]);
        System.clearProperty("ddb.support.fixture.initialized");
        try (URLClassLoader parent = new URLClassLoader(new URL[] { hiddenJar.toUri().toURL() }, clean) {
            @Override public URL getResource(String name) { return null; }
        }) {
            try {
                BundledSupport.verify(hiddenJar, parent);
                throw new AssertionError("resource-hidden parent class was admitted");
            } catch (SecurityException expected) {
                if (!expected.getMessage().contains("bundled support class conflicts with parent")) throw expected;
            }
            if (System.getProperty("ddb.support.fixture.initialized") != null)
                throw new AssertionError("parent collision initialized a class");
        }
        System.out.println("Verified clean and conflicting parent loaders");
    }
}
