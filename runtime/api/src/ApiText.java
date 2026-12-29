import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import jdk.internal.org.objectweb.asm.Opcodes;

/** Reads Google's list of Android's public classes ("Signature format: 2.0"). */
final class ApiText {
    private static final Map<String, Integer> MODIFIERS = Map.ofEntries(Map.entry("public", Opcodes.ACC_PUBLIC), Map.entry("protected", Opcodes.ACC_PROTECTED),
            Map.entry("private", Opcodes.ACC_PRIVATE), Map.entry("static", Opcodes.ACC_STATIC), Map.entry("final", Opcodes.ACC_FINAL),
            Map.entry("abstract", Opcodes.ACC_ABSTRACT), Map.entry("synchronized", 0), Map.entry("native", 0), Map.entry("default", 0),
            Map.entry("strictfp", 0), Map.entry("volatile", Opcodes.ACC_VOLATILE), Map.entry("transient", Opcodes.ACC_TRANSIENT), Map.entry("sealed", 0));

    private final String text;
    private int next;
    private final Map<String, ApiClass> classes = new LinkedHashMap<>();

    private ApiText(String text) { this.text = text; }

    static Map<String, ApiClass> read(String text) {
        ApiText reader = new ApiText(text);
        reader.readAll();
        return reader.classes;
    }

    private void readAll() {
        for (List<String> words; !(words = statement()).isEmpty();) {
            if (!words.get(0).equals("package") || !last(words).equals("{")) throw new IllegalArgumentException("not a package: " + words);
            String folder = String.join("", words.subList(1, words.size() - 1)).replace('.', '/') + "/";
            for (words = statement(); !words.equals(List.of("}")); words = statement()) readClass(folder, words);
        }
    }
    private static String last(List<String> words) { return words.get(words.size() - 1); }

    private void readClass(String folder, List<String> header) {
        ApiType types = new ApiType(header, Map.of());
        int access = modifiers(types);
        String kind = types.take();
        access |= switch (kind) {
            case "class" -> Opcodes.ACC_SUPER;
            case "interface" -> Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT;
            case "@interface" -> Opcodes.ACC_ANNOTATION | Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT;
            case "enum" -> Opcodes.ACC_ENUM | Opcodes.ACC_SUPER;
            default -> throw new IllegalArgumentException("neither a class nor an interface: " + header);
        };
        StringBuilder written = new StringBuilder(types.take());
        while (types.peek().startsWith(".")) written.append(types.take());
        String name = folder + written.toString().replace('.', '$');
        types.readParameters();
        String above = kind.equals("enum") ? "java/lang/Enum" : "java/lang/Object";
        List<String> interfaces = new ArrayList<>();
        if (kind.equals("@interface")) interfaces.add("java/lang/annotation/Annotation");
        while (!types.skip("{")) {
            if (types.skip("implements") || kind.equals("interface") && types.skip("extends")) {
                do interfaces.add(inside(types.read())); while (!Set.of("{", "implements", "extends").contains(types.peek()));
            } else {
                types.expect("extends");
                above = inside(types.read());
            }
        }

        boolean isInterface = (access & Opcodes.ACC_INTERFACE) != 0;
        // The compiler gives a class inside another one this too.
        String outer = !isInterface && !kind.equals("enum") && name.contains("$") && (access & Opcodes.ACC_STATIC) == 0
                ? "L" + name.substring(0, name.lastIndexOf('$')) + ";" : "";
        List<ApiClass.Member> methods = new ArrayList<>(), fields = new ArrayList<>();
        Set<String> found = new HashSet<>();
        for (List<String> words = statement(); !words.equals(List.of("}")); words = statement()) {
            ApiType member = new ApiType(words, types.parameters());
            String what = member.take();
            boolean isField = what.equals("field") || what.equals("enum_constant");
            ApiClass.Member read = isField ? field(member, what) : method(member, what, outer, isInterface);
            if (found.add(read.name() + " " + read.type())) (isField ? fields : methods).add(read);
        }
        if (classes.put(name, new ApiClass(name, access & ~Opcodes.ACC_STATIC, above, interfaces, methods, fields)) != null)
            throw new IllegalArgumentException("the same class twice: " + name);
    }
    private static String inside(String descriptor) { return descriptor.substring(1, descriptor.length() - 1); }

    private static int modifiers(ApiType words) {
        int access = 0;
        while (MODIFIERS.containsKey(words.peek())) access |= MODIFIERS.get(words.take());
        return access;
    }

    private static ApiClass.Member method(ApiType words, String what, String outer, boolean ofInterface) {
        if (!what.equals("method") && !what.equals("ctor")) throw new IllegalArgumentException("neither a method nor a field: " + what);
        boolean hasBody = false;
        int access = 0;
        for (; MODIFIERS.containsKey(words.peek()); access |= MODIFIERS.get(words.take())) hasBody |= words.peek().equals("default") || words.peek().equals("static");
        words.readParameters();
        boolean constructor = what.equals("ctor");
        String result = constructor ? "V" : words.read();
        String name = words.take();
        while (constructor && words.peek().startsWith(".")) words.take();
        StringBuilder type = new StringBuilder(constructor ? "(" + outer : "(");
        words.expect("(");
        while (!words.skip(")")) {
            words.skip("final");
            type.append(words.read());
            // Some have names.
            if (!words.peek().equals(",") && !words.peek().equals(")")) words.take();
            words.skip(",");
        }
        if (ofInterface && !hasBody) access |= Opcodes.ACC_ABSTRACT;
        return new ApiClass.Member(constructor ? "<init>" : name, type + ")" + result, access, null);
    }

    private static ApiClass.Member field(ApiType words, String what) {
        int access = modifiers(words) | (what.equals("field") ? 0 : Opcodes.ACC_ENUM);
        String type = words.read(), name = words.take();
        Object value = null;
        if (words.skip("=")) {
            StringBuilder written = new StringBuilder();
            while (!words.peek().equals(";")) written.append(words.take());
            value = value(type, written.toString());
        }
        return new ApiClass.Member(name, type, access, value);
    }

    /** As a class file has it: small numbers are an int. */
    static Object value(String type, String written) {
        switch (type) {
            case "Ljava/lang/String;": return text(written.substring(1, written.length() - 1));
            case "Z": return Boolean.parseBoolean(written) ? 1 : 0;
            case "C": return written.startsWith("'") ? (int) text(written.substring(1, written.length() - 1)).charAt(0) : Integer.decode(written);
            case "B": case "S": case "I": return Integer.decode(written);
            case "J": return Long.decode(written.replaceAll("[lL]$", ""));
            case "F": return (float) real(written);
            case "D": return real(written);
            default: throw new IllegalArgumentException("a constant of type " + type);
        }
    }
    private static String text(String written) {
        return Pattern.compile("\\\\(?:u([0-9a-fA-F]{4})|.)").matcher(written).replaceAll(found ->
                Matcher.quoteReplacement(found.group(1) == null ? found.group().translateEscapes() : "" + (char) Integer.parseInt(found.group(1), 16)));
    }
    /** What is not a number is written as (0.0/0.0), and what is endless as (1.0/0.0). */
    private static double real(String written) {
        if (!written.startsWith("(")) return written.endsWith("f") ? Float.parseFloat(written) : Double.parseDouble(written);
        String[] parts = written.substring(1, written.length() - 1).split("/");
        return Double.parseDouble(parts[0]) / Double.parseDouble(parts[1]);
    }

    /** The words up to and with the next ";", "{" or "}", without comments and annotations. */
    private List<String> statement() {
        List<String> words = new ArrayList<>();
        while (true) {
            while (next < text.length() && Character.isWhitespace(text.charAt(next))) next++;
            if (next == text.length()) {
                if (words.isEmpty()) return words;
                throw new IllegalArgumentException("it ends after " + words);
            }
            if (text.startsWith("//", next)) {
                int end = text.indexOf('\n', next);
                next = end < 0 ? text.length() : end;
                continue;
            }
            String word = word();
            if (word.startsWith("@") && !word.equals("@interface")) {
                if (next < text.length() && text.charAt(next) == '(') skipArguments();
                continue;
            }
            // What an annotation gives if nothing is said can have braces.
            if (word.equals("default") && last(words.isEmpty() ? List.of("") : words).equals(")")) {
                while (!word().equals(";")) while (Character.isWhitespace(text.charAt(next))) next++;
                word = ";";
            }
            words.add(word);
            if (word.equals(";") || word.equals("{") || word.equals("}")) return words;
        }
    }

    private void skipArguments() {
        int depth = 0;
        do {
            String word = word();
            if (word.equals("(")) depth++;
            if (word.equals(")")) depth--;
            while (Character.isWhitespace(text.charAt(next))) next++;
        } while (depth > 0);
    }

    /** A name with its dots, a number, a text or one character. A name after ">" starts with its dot. */
    private String word() {
        int start = next;
        char first = text.charAt(next++);
        if (first == '"' || first == '\'') {
            while (text.charAt(next) != first) next += text.charAt(next) == '\\' ? 2 : 1;
            next++;
        } else if (text.startsWith("...", start)) {
            next = start + 3;
        } else if (isPart(first) || first == '@' || first == '-' || first == '.') {
            while (next < text.length() && (isPart(text.charAt(next)) || text.charAt(next) == '.' && !text.startsWith("...", next)
                    || text.charAt(next) == '-' && Character.isDigit(first) && text.charAt(next - 1) == 'E')) next++;
        }
        return text.substring(start, next);
    }
    private static boolean isPart(char letter) { return Character.isJavaIdentifierPart(letter); }
}
