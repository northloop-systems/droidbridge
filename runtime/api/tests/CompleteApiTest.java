import ddb.testing.Check;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.regex.Pattern;
import javax.tools.ToolProvider;

final class CompleteApiTest {
    /** What the added code calls; the real one is with Android's classes. */
    private static final String MISSING = "package ddb.runtime; public class Missing { public static void used(String name) { System.setProperty(\"used\", System.getProperty(\"used\", \"\") + name + \" \"); } }";

    private static Path folder() throws Exception { return Files.createTempDirectory(Path.of(System.getProperty("ddb.testData")), "api"); }
    /** Compile these classes of the package {@code a}, against the classes there. */
    private static void compile(Path folder, String... sources) throws Exception {
        Path from = folder();
        String[] files = new String[sources.length];
        for (int i = 0; i < sources.length; i++) {
            var name = Pattern.compile("(?:class|enum) (\\w+)").matcher(sources[i]);
            Check.that(name.find(), "a class");
            files[i] = Files.writeString(from.resolve(name.group(1) + ".java"), sources[i]).toString();
        }
        String[] arguments = {"-nowarn", "-source", "8", "-target", "8", "-Xlint:-options", "-d", folder.toString(), "-cp", folder.toString()};
        String[] all = java.util.stream.Stream.concat(Arrays.stream(arguments), Arrays.stream(files)).toArray(String[]::new);
        ByteArrayOutputStream said = new ByteArrayOutputStream();
        int[] result = {1};
        // It needs more stack than a test gets.
        Thread compiler = new Thread(null, () -> result[0] = ToolProvider.getSystemJavaCompiler().run(null, said, said, all), "javac", 16 << 20);
        compiler.start();
        compiler.join();
        Check.equal("0 ", result[0] + " " + said);
    }
    private static List<String> complete(Path folder, String list, String... own) throws Exception {
        compile(folder, own.length == 0 ? new String[] {MISSING} : own);
        if (own.length != 0) compile(folder, MISSING);
        return CompleteApi.run(list, folder);
    }
    private static ClassLoader load(Path folder) throws Exception { return new URLClassLoader(new URL[] {folder.toUri().toURL()}); }
    private static String used() {
        String used = System.getProperty("used", "");
        System.clearProperty("used");
        return used;
    }

    static void addsWhatIsMissing() throws Exception {
        Path folder = folder();
        Check.equal(List.of(), complete(folder, """
                package a {
                  public class Own implements java.lang.Runnable {
                    ctor public Own();
                    ctor public Own(int, long, String);
                    method public int size();
                    method public String name(double, int[]);
                    method public static long count();
                    method public boolean drawn();
                    method public a.Own with(int);
                    method protected float part();
                    field public static final int FIVE = 5; // 0x5
                    field public static final String TEXT = "text";
                    field public int open;
                  }
                  public class Below extends a.Own {
                    ctor public Below(int, long, String, int);
                    method public int size();
                    method public char letter();
                  }
                }
                """, "package a; public class Own { final int size; public Own() { this(3); } Own(int size) { this.size = size; } public int size() { return size; } final boolean drawn() { return true; } }"));
        compile(folder, "package a; class Use extends Below { Use() { super(1, 2, \"\", 3); } @Override public boolean drawn() { return false; }"
                + " public static String all() { Own own = new Own(); Below below = new Below(1, 2, \"\", 3); Runnable run = own; run.run();"
                + " return own.size() + own.name(1, null) + Own.count() + own.drawn() + (own.with(1) == own) + own.part() + Own.FIVE + Own.TEXT + own.open + below.size() + (int) below.letter() + new Use().drawn(); } }");
        used();
        Class<?> use = load(folder).loadClass("a.Use");
        var all = use.getDeclaredMethod("all");
        all.setAccessible(true);
        Check.equal("3null0truetrue0.05text000false", all.invoke(null));
        Check.equal("a.Own a.Below a.Own.run a.Own.name a.Own.count a.Own.with a.Own.part a.Below.letter a.Own a.Below ", used());
    }

    static void makesWholeClasses() throws Exception {
        Path folder = folder();
        Check.equal(List.of(), complete(folder, """
                package a {
                  public abstract class Shape implements java.util.Iterator<java.lang.String> {
                    method public abstract int sides();
                    method public void draw();
                  }
                  public class Square extends a.Shape {
                    ctor public Square();
                    method public int sides();
                  }
                  public class Odd extends a.Shape {
                    ctor public Odd(int);
                  }
                  public class Problem extends java.lang.Exception {
                    ctor public Problem(String, int);
                  }
                  public interface Watcher {
                    method public void seen(int);
                    method public default int often();
                    method public static a.Watcher none();
                    field public static final int LIMIT = 9; // 0x9
                  }
                  protected static class Shape.Hidden {
                  }
                  public enum Colour {
                    method public static a.Colour valueOf(String);
                    method public static a.Colour[] values();
                    method public int code();
                    enum_constant public static final a.Colour RED;
                    enum_constant public static final a.Colour BLUE;
                    field public static final a.Colour BEST;
                  }
                }
                """));
        compile(folder, "package a; class Use { public static String all() throws Exception { Watcher watcher = x -> { }; Shape square = new Square(), odd = new Odd(1); square.draw();"
                + " String text = square.sides() + \" \" + odd.hasNext() + odd.next() + new Problem(\"why\", 1).getMessage() + watcher.often() + Watcher.none() + Watcher.LIMIT;"
                + " switch (Colour.valueOf(\"BLUE\")) { case RED: text += \"red\"; break; case BLUE: text += \"blue\"; }"
                + " return text + Colour.values().length + Colour.BLUE.ordinal() + Colour.BLUE.code() + Colour.BEST + Class.forName(\"a.Shape$Hidden\").getName(); } }");
        ClassLoader loader = load(folder);
        var all = loader.loadClass("a.Use").getDeclaredMethod("all");
        all.setAccessible(true);
        Check.equal("0 falsenullwhy0null9blue210nulla.Shape$Hidden", all.invoke(null));
        Check.that(Modifier.isAbstract(loader.loadClass("a.Shape").getMethod("sides").getModifiers()), "abstract");
        Check.fails(ReflectiveOperationException.class, "", () -> loader.loadClass("a.Colour").getMethod("valueOf", String.class).invoke(null, "GREEN"));
    }

    static void aConstructorForThePackageIsBetterThanNone() throws Exception {
        Path folder = folder();
        Check.equal(List.of(), complete(folder, "package a { public class A { } public class B extends a.A { ctor public B(int); } }", "package a; public class A { A() { } }"));
        load(folder).loadClass("a.B").getConstructor(int.class).newInstance(1);
        Path other = folder();
        Check.fails(IllegalStateException.class, "no constructor", () -> complete(other, "package a { public class A { } } package b { public class B extends a.A { ctor public B(int); } }", "package a; public class A { A() { } }"));
    }

    static void saysWhereItsOwnClassesAreWrong() throws Exception {
        List<String> wrong = complete(folder(), """
                package a {
                  public class A extends java.util.ArrayList {
                    method public void run();
                    field public static final int ONE = 1;
                    field public int two;
                  }
                  public interface B {
                  }
                  public enum C {
                    enum_constant public static final a.C ONE;
                    enum_constant public static final a.C TWO;
                  }
                }
                """, "package a; public class A { public static final int ONE = 2; public static int two; public static void run() { } }", "package a; class B { }", "package a; public enum C { ONE }");
        Check.equal(List.of("a/A extends java/lang/Object instead of java/util/ArrayList", "a/A.ONE is static I 2 instead of static I 1", "a/A.two is static I instead of I",
                "a/A.run()V is static and should not be, or the other way round", "a/B is a class instead of an interface, or the other way round", "a/C lacks TWO"), wrong);
    }

    static void theCommandNeedsTwoArguments() { Check.fails(IllegalArgumentException.class, "usage", () -> CompleteApi.main(new String[0])); }
}
