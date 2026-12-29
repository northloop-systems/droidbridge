package ddb.runtime;

import ddb.testing.Check;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

/** That it loads libraries is tested with the bridge itself, in runtime/calls. */
final class LibrariesTest {
    static void namesAreThoseOfJni() {
        Check.equal("Java_a_B_run\0Java_a_B_run__\0", Libraries.symbols("a/B", "run", "()V"));
        Check.equal("Java_a_1b_C_00024D_x_1y\0Java_a_1b_C_00024D_x_1y___3ILjava_lang_String_2J\0",
                Libraries.symbols("a_b/C$D", "x_y", "([ILjava/lang/String;J)Ljava/lang/Object;"));
        Check.equal("Java_A__000e4\0Java_A__000e4__Z\0", Libraries.symbols("A", "\u00e4", "(Z)V"));
    }

    static void theListIsChecked() throws Exception {
        Path file = Path.of(System.getProperty("ddb.testData"), "methods");
        Files.write(file, Arrays.asList("a/B\tc\t()V", "a/B\tc"));
        Check.fails(IllegalArgumentException.class, "not a native method", () -> {
            try {
                Libraries.configure(null, file);
            } catch (java.io.IOException failure) {
                throw new AssertionError(failure);
            }
        });
        Check.fails(UnsatisfiedLinkError.class, "no library game.so", () -> Libraries.load("game.so"));
    }

    static void theClassLoaderKnowsNoMissingLibrary() throws Exception {
        try (AppClassLoader loader = new AppClassLoader(new URL("file:/none.jar"), null)) {
            Check.equal(null, loader.findLibrary("missing"));
        }
    }
}
