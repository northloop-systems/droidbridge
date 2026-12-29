import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Reads types as Java writes them, and says what they are in a class file. */
final class ApiType {
    private static final Map<String, String> PRIMITIVES = Map.of("void", "V", "boolean", "Z", "byte", "B", "char", "C",
            "short", "S", "int", "I", "long", "J", "float", "F", "double", "D");

    private final List<String> words;
    private int next;
    /** The type parameters that are known here, and what remains of them in a class file. */
    private final Map<String, String> parameters;

    ApiType(List<String> words, Map<String, String> parameters) {
        this.words = words;
        this.parameters = new HashMap<>(parameters);
    }

    /** "" at the end. */
    String peek() { return next < words.size() ? words.get(next) : ""; }
    String take() {
        if (next == words.size()) throw new IllegalArgumentException("incomplete: " + words);
        return words.get(next++);
    }
    boolean skip(String word) {
        if (!peek().equals(word)) return false;
        next++;
        return true;
    }
    void expect(String word) { if (!skip(word)) throw new IllegalArgumentException(word + " instead of \"" + peek() + "\": " + words); }
    Map<String, String> parameters() { return parameters; }

    /** {@code <T extends A & B, U>}, if there is something like this. A later one can be the bound of an earlier one. */
    void readParameters() {
        if (!peek().equals("<")) return;
        int start = next;
        for (int round = 0; round < 2; round++) {
            next = start + 1;
            do {
                String name = take(), bound = "Ljava/lang/Object;";
                if (skip("extends")) {
                    bound = read();
                    while (skip("&")) read();
                }
                parameters.put(name, bound);
            } while (skip(","));
            expect(">");
        }
    }

    /** The next type, without what is only for the compiler. */
    String read() {
        StringBuilder name = new StringBuilder(take());
        arguments();
        while (peek().startsWith(".") && !peek().equals("...")) {
            name.append(take());
            arguments();
        }
        String type = descriptor(name.toString());
        while (skip("[")) {
            expect("]");
            type = "[" + type;
        }
        return skip("...") ? "[" + type : type;
    }

    private void arguments() {
        if (!skip("<")) return;
        do {
            if (skip("?")) { if (skip("extends") || skip("super")) read(); }
            else read();
        } while (skip(","));
        expect(">");
    }

    private String descriptor(String name) {
        String known = parameters.getOrDefault(name, PRIMITIVES.get(name));
        return known != null ? known : "L" + internal(name) + ";";
    }

    /** Packages have small letters; what follows the first class is inside of it. */
    static String internal(String name) {
        List<String> packages = new ArrayList<>(), classes = new ArrayList<>();
        for (String part : name.split("\\."))
            (classes.isEmpty() && !Character.isUpperCase(part.charAt(0)) ? packages : classes).add(part);
        if (classes.isEmpty()) throw new IllegalArgumentException("not a class: " + name);
        String inside = String.join("$", classes);
        return packages.isEmpty() ? "java/lang/" + inside : String.join("/", packages) + "/" + inside;
    }
}
