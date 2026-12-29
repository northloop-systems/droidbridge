package ddb.runtime;

import ddb.testing.Check;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

final class NativeBootstrapTest {
    private static final ClassLoader APP = NativeBootstrapTest.class.getClassLoader();
    private static final String FIRST = "game/Player\tfirst\t()V\tI";
    private static final String SECOND = "game/Player\tsecond\t(I)I\tS";
    private static final String TAKE = "game/Player\ttake\t(Lgame/Player;)V\tI";

    private static void refuses(String why, String... lines) {
        Check.fails(IllegalArgumentException.class, why, () -> NativeBootstrap.plan(APP, List.of(lines), new ArrayList<>()));
    }

    static void tellsTheBridgeWhatThereIs() throws Exception {
        List<String> owners = new ArrayList<>();
        Check.equal("1 3\ngame/Player\n0 I first ()V\n0 S second (I)I\n0 I take (Lgame/Player;)V\n",
                NativeBootstrap.plan(APP, List.of(TAKE, SECOND, FIRST), owners));
        Check.equal(List.of("game/Player"), owners);
    }

    static void refusesWhatIsNotInTheClasses() {
        refuses("no, too many or repeated");
        refuses("no, too many or repeated", FIRST, FIRST);
        refuses("does not have", "game/Player\tnotNative\t()V\tI");
        refuses("does not have", "game/Player\tsecond\t(I)I\tI");
        refuses("not a class of the app", "java/lang/Object\thashCode\t()I\tI");
        for (String line : new String[] {"", FIRST + "\t", "Player\tfirst\t()V\tI", "game/Player\ta b\t()V\tI", "game/Player\tfirst\t(D)V\tI",
                "game/Player\tfirst\t()V\tX", "a/" + "x".repeat(240) + "\tfirst\t()V\tI", "game/Player\t" + "x".repeat(65) + "\t()V\tI"})
            refuses("unsupported native declaration", line);
        Check.fails(ClassNotFoundException.class, "game.None", () -> NativeBootstrap.plan(APP, List.of("game/None\ta\t()V\tI"), new ArrayList<>()));
        String[] many = new String[129];
        for (int i = 0; i < many.length; i++) many[i] = "game/Player\ta" + i + "\t()V\tI";
        refuses("no, too many or repeated", many);
    }

    static void knowsTheShapes() {
        for (String shape : new String[] {"()V", "(J)Z", "([B)[B", "(IIII)V", "(Landroid/view/Surface;)I", "(La/b;)V", "(La/b$C;)Z"})
            Check.that(NativeBootstrap.isSupported(shape), shape);
        for (String shape : new String[] {"", "()F", "(ZZ)V", "(La/b;)I", "(Lb;)V", "(Ljava/util/List;)V", "(Landroid/x/Y;)V", "(Lddb/a/B;)V",
                "(Lcom/sun/A;)V", "(La/" + "b".repeat(240) + ";)V"})
            Check.that(!NativeBootstrap.isSupported(shape), shape);
    }

    static void aLongListIsRefusedUnread() throws Exception {
        Path file = Files.createTempFile(Path.of(System.getProperty("ddb.testData")), "native", "");
        Files.write(file, new byte[32769]);
        Check.fails(IllegalArgumentException.class, "too many native declarations", () -> NativeBootstrap.prepareGeneral(APP, file));
    }
}
