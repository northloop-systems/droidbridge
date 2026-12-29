import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import jdk.internal.org.objectweb.asm.ClassReader;
import jdk.internal.org.objectweb.asm.ClassWriter;
import jdk.internal.org.objectweb.asm.tree.ClassNode;

/** {@code CompleteApi LIST CLASSES}: completes the classes in a folder. */
final class CompleteApi {
    private CompleteApi() { }

    public static void main(String[] arguments) throws IOException {
        if (arguments.length != 2) throw new IllegalArgumentException("usage: CompleteApi LIST CLASSES");
        List<String> wrong = run(Files.readString(Path.of(arguments[0])), Path.of(arguments[1]));
        wrong.forEach(System.err::println);
        if (!wrong.isEmpty()) System.exit(1);
    }

    /** What is not as in the list. */
    static List<String> run(String list, Path folder) throws IOException {
        Map<String, ClassNode> own = new TreeMap<>();
        List<Path> files;
        try (var found = Files.walk(folder)) { files = found.filter(file -> file.toString().endsWith(".class")).toList(); }
        for (Path file : files) {
            ClassNode node = new ClassNode();
            new ClassReader(Files.readAllBytes(file)).accept(node, 0);
            own.put(node.name, node);
        }
        Completer completer = new Completer(own, ApiText.read(list));
        List<ClassNode> all = new ArrayList<>(completer.complete());
        all.addAll(own.values());
        for (ClassNode node : all) {
            ClassWriter writer = new ClassWriter(ClassWriter.COMPUTE_MAXS);
            node.accept(writer);
            Path file = folder.resolve(node.name + ".class");
            Files.createDirectories(file.getParent());
            Files.write(file, writer.toByteArray());
        }
        return completer.wrong;
    }
}
