import ddb.testing.Check;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import jdk.internal.org.objectweb.asm.Opcodes;

final class ApiTextTest {
    private static ApiClass read(String name, String... lines) { return ApiText.read("// Signature format: 2.0\npackage a.b {\n" + String.join("\n", lines) + "\n}\n").get(name); }
    /** Its methods and fields as text. */
    private static String show(ApiClass api) {
        return java.util.stream.Stream.concat(api.methods().stream(), api.fields().stream())
                .map(m -> m.name() + " " + m.type() + " " + m.access() + (m.value() == null ? "" : " " + m.value())).collect(Collectors.joining("\n"));
    }

    static void readsClasses() {
        Map<String, ApiClass> found = ApiText.read("package a.b {\n\n  @Deprecated @Size(min={1, 2}, text=\")\") public abstract class One<T extends a.b.Two & java.util.List<T>> extends a.b.Two<T> implements a.b.Two.In java.util.List<T> {\n  }\n\n"
                + "  public class Two {\n  }\n\n  protected static interface Two.In extends java.lang.Runnable java.util.List<java.lang.String> {\n  }\n\n  public enum Three {\n  }\n\n}\n\npackage c {\n  public @interface Mark {\n  }\n}\n");
        Check.equal(List.of("a/b/One", "a/b/Two", "a/b/Two$In", "a/b/Three", "c/Mark"), List.copyOf(found.keySet()));
        Check.equal("a/b/Two [a/b/Two$In, java/util/List]", found.get("a/b/One").above() + " " + found.get("a/b/One").interfaces());
        Check.equal(Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT | Opcodes.ACC_SUPER, found.get("a/b/One").access());
        Check.equal("java/lang/Object []", found.get("a/b/Two").above() + " " + found.get("a/b/Two").interfaces());
        Check.equal(Opcodes.ACC_PROTECTED | Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT, found.get("a/b/Two$In").access());
        Check.equal(List.of("java/lang/Runnable", "java/util/List"), found.get("a/b/Two$In").interfaces());
        Check.equal("java/lang/Enum", found.get("a/b/Three").above());
        Check.equal(List.of("java/lang/annotation/Annotation"), found.get("c/Mark").interfaces());
        Check.equal(Map.of(), ApiText.read("// nothing"));
    }

    static void readsMethods() {
        ApiClass api = read("a/b/C", "public class C<E> {",
                "ctor public C(@IntRange(from=1, to=(2)) int, String...);",
                "method @Nullable public <T extends android.view.View, U extends T, V> T find(U, V, E, final long size);",
                "method protected static final synchronized void run(java.util.Map.Entry<? super E,java.util.List<?>[]>[], a.b.C<E>.In, char[][]) throws java.io.IOException;",
                "method public default byte[] at();", "}");
        Check.equal("<init> (I[Ljava/lang/String;)V 1\nfind (Landroid/view/View;Ljava/lang/Object;Ljava/lang/Object;J)Landroid/view/View; 1\n"
                + "run ([Ljava/util/Map$Entry;La/b/C$In;[[C)V 28\nat ()[B 1", show(api));
        // A class inside another one gets that one, and an interface only has methods without code.
        Check.equal("<init> (La/b/C;I)V 1", show(read("a/b/C$In", "public class C.In {", "ctor public C.In(int);", "}")));
        Check.equal("<init> (I)V 1", show(read("a/b/C$In", "public static class C.In {", "ctor public C.In(int);", "}")));
        Check.equal("a ()V 1025\nb ()V 1\nc ()V 9", show(read("a/b/I", "public interface I {", "method public void a();", "method public default void b();", "method public static void c();", "}")));
        Check.equal("a ()[I 1025\nb ()Ljava/lang/String; 1025", show(read("a/b/M", "public @interface M {", "method public abstract int[] a() default {1, 2};", "method public abstract String b() default \"}\";", "}")));
    }

    static void readsConstants() {
        Check.equal("A I 25 -5\nB J 25 9223372036854775807\nC Ljava/lang/String; 25 a\"//;\u00e9\\\nD F 25 1.4E-45\nE D 25 NaN\nF F 25 -Infinity\nG Z 25 1\nH C 25 97\nI C 25 7\nJ I 25 255\nK [I 25\nL I 17",
                show(read("a/b/C", "public class C {", "field public static final int A = -5; // 0xfffffffb", "field public static final long B = 9223372036854775807L; // 0x7fffffffffffffffL",
                        "field public static final String C = \"a\\\"//;\\u00e9\\\\\";", "field public static final float D = 1.4E-45f;", "field public static final double E = (0.0/0.0);",
                        "field public static final float F = (-1.0f/0.0f);", "field public static final boolean G = true;", "field public static final char H = 'a';", "field public static final char I = 7; // 0x0007",
                        "field public static final int J = 0xff;", "field public static final int[] K;", "field public final int L;", "}")));
        Check.equal("ONE La/b/E; 16409", show(read("a/b/E", "public enum E {", "enum_constant public static final a.b.E ONE;", "}")));
    }

    static void refusesWhatItDoesNotKnow() {
        for (String wrong : new String[] {"class A { }", "package a { public thing A { } }", "package a { public class A { method public void b(); }", "package a { public class A { other public int b; } }",
                "package a { public class A { } public class A { } }", "package a { public class A { field public static final Object B = 1; } }", "package a { public class A { method public void b(int; } }",
                "package a { public class A { method public a.b c(); } }"})
            Check.fails(IllegalArgumentException.class, "", () -> ApiText.read(wrong));
    }
}
