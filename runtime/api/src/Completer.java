import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import jdk.internal.org.objectweb.asm.Opcodes;
import jdk.internal.org.objectweb.asm.Type;
import jdk.internal.org.objectweb.asm.tree.ClassNode;
import jdk.internal.org.objectweb.asm.tree.FieldNode;
import jdk.internal.org.objectweb.asm.tree.MethodNode;

/**
 * Gives DroidBridge's classes what they lack of the list, and makes the classes that it does not
 * have. What is added does nothing: it says once that the app used it, and answers null, 0 or,
 * where a class answers with its own kind, itself.
 */
final class Completer {
    private static final int VISIBLE = Opcodes.ACC_PUBLIC | Opcodes.ACC_PROTECTED | Opcodes.ACC_PRIVATE;

    private static final Pattern DRAWING = Pattern.compile("android/opengl/(GLES[123].*\\.gl|EGL(1[45]|Ext)\\.egl)[A-Z].*");

    private final Map<String, ClassNode> own;
    private final Map<String, ApiClass> listed;
    private final Shapes shapes;
    /** What DroidBridge's own classes have that is not as in the list. */
    final List<String> wrong = new ArrayList<>();

    Completer(Map<String, ClassNode> own, Map<String, ApiClass> listed) {
        this.own = own;
        this.listed = listed;
        shapes = new Shapes(Map.copyOf(own), listed);
    }

    /** DroidBridge's classes change, and the result is those that are new. */
    List<ClassNode> complete() {
        List<ClassNode> all = new ArrayList<>();
        for (ApiClass api : listed.values()) {
            if (isJavas(api.name())) continue;
            ClassNode ours = own.get(api.name());
            ClassNode node = ours != null ? ours : create(api);
            // Later classes ask what this one has, and must not see what is only added now.
            if (ours != null) shapes.of(api.name());
            Additions added = new Additions(api, node, ours != null);
            added.add();
            if (ours == null) all.add(node);
        }
        return all;
    }

    /** Java has these by itself. */
    private static boolean isJavas(String name) {
        if (name.startsWith("java/")) return true;
        try {
            Class.forName(name.replace('/', '.'), false, ClassLoader.getPlatformClassLoader());
            return true;
        } catch (ClassNotFoundException androids) {
            return false;
        }
    }

    private static ClassNode create(ApiClass api) {
        ClassNode node = new ClassNode();
        node.version = Opcodes.V1_8;
        node.name = api.name();
        node.access = api.access() & ~(Opcodes.ACC_PROTECTED | Opcodes.ACC_STATIC);
        // It has to be possible to load a class that others only see by a method's type.
        if ((api.access() & Opcodes.ACC_PROTECTED) != 0) node.access |= Opcodes.ACC_PUBLIC;
        node.superName = api.above();
        node.interfaces = new ArrayList<>(api.interfaces());
        return node;
    }

    /** What one class gets. */
    private final class Additions {
        private final ApiClass api;
        private final ClassNode node;
        private final boolean isOurs, isInterface, isEnum;

        Additions(ApiClass api, ClassNode node, boolean isOurs) {
            this.api = api;
            this.node = node;
            this.isOurs = isOurs;
            isInterface = (node.access & Opcodes.ACC_INTERFACE) != 0;
            isEnum = (api.access() & Opcodes.ACC_ENUM) != 0;
        }

        void add() {
            if (isOurs) compare();
            for (ApiClass.Member field : api.fields()) addField(field);
            if (isEnum && !isOurs) Stubs.addEnum(node, api.fields().stream().filter(f -> (f.access() & Opcodes.ACC_ENUM) != 0).map(ApiClass.Member::name).toList());
            for (ApiClass.Member method : api.methods()) if (!(isEnum && isOfEveryEnum(method))) addMethod(method);
            if (isInterface) return;
            if (!isOurs && !isEnum && find("<init>", "()V") == null) node.methods.add(constructor("()V", Opcodes.ACC_PROTECTED | Opcodes.ACC_SYNTHETIC, false));
            if ((node.access & Opcodes.ACC_ABSTRACT) == 0) keepPromises();
        }

        private boolean isOfEveryEnum(ApiClass.Member method) {
            return method.name().equals("values") && method.type().startsWith("()") || method.name().equals("valueOf") && method.type().startsWith("(Ljava/lang/String;)");
        }
        private List<String> above() { return Stream.concat(Stream.of(node.superName), node.interfaces.stream()).toList(); }
        private MethodNode find(String name, String type) {
            return node.methods.stream().filter(method -> method.name.equals(name) && method.desc.equals(type)).findFirst().orElse(null);
        }

        /** An app may only see as much as the list says, and may do as much. */
        private void compare() {
            if (isInterface != ((api.access() & Opcodes.ACC_INTERFACE) != 0)) wrong.add(api.name() + " is a class instead of an interface, or the other way round");
            else if (!isInterface && !shapes.isA(node.superName, api.above())) wrong.add(api.name() + " extends " + node.superName + " instead of " + api.above());
            node.access = open(node.access, api.access());
            for (String each : api.interfaces()) if (!shapes.isA(api.name(), each)) node.interfaces.add(each);
        }
        private int open(int ours, int listed) {
            if ((listed & Opcodes.ACC_PUBLIC) != 0) ours = ours & ~VISIBLE | Opcodes.ACC_PUBLIC;
            else if ((ours & Opcodes.ACC_PUBLIC) == 0) ours = ours & ~VISIBLE | Opcodes.ACC_PROTECTED;
            return (listed & Opcodes.ACC_FINAL) == 0 ? ours & ~Opcodes.ACC_FINAL : ours;
        }

        private void addField(ApiClass.Member wanted) {
            for (FieldNode field : node.fields) {
                if (!field.name.equals(wanted.name())) continue;
                if (!field.desc.equals(wanted.type()) || ((field.access ^ wanted.access()) & Opcodes.ACC_STATIC) != 0
                        || field.value != null && wanted.value() != null && !field.value.equals(wanted.value()))
                    wrong.add(api.name() + "." + field.name + " is " + show(field.access, field.desc, field.value) + " instead of " + show(wanted.access(), wanted.type(), wanted.value()));
                // Java lets only an interface's own fields be changed by nobody.
                boolean wasFinal = (field.access & Opcodes.ACC_FINAL) != 0;
                field.access = open(field.access, wanted.access()) | (wasFinal ? Opcodes.ACC_FINAL : 0);
                return;
            }
            if (isOurs && (wanted.access() & Opcodes.ACC_ENUM) != 0) wrong.add(api.name() + " lacks " + wanted.name());
            else node.fields.add(new FieldNode(isInterface ? Opcodes.ACC_PUBLIC | Opcodes.ACC_STATIC | Opcodes.ACC_FINAL : wanted.access(), wanted.name(), wanted.type(), null, wanted.value()));
        }

        private String show(int access, String type, Object value) { return ((access & Opcodes.ACC_STATIC) != 0 ? "static " : "") + type + (value == null ? "" : " " + value); }

        private void addMethod(ApiClass.Member wanted) {
            String name = wanted.name(), type = wanted.type();
            MethodNode ours = find(name, type);
            if (ours != null) {
                if (((ours.access ^ wanted.access()) & Opcodes.ACC_STATIC) != 0) wrong.add(api.name() + "." + name + type + " is static and should not be, or the other way round");
                ours.access = open(ours.access, wanted.access());
            } else if (name.equals("<init>")) {
                node.methods.add(constructor(type, wanted.access() & VISIBLE, true));
            } else if (!isOurs && (wanted.access() & Opcodes.ACC_ABSTRACT) != 0) {
                MethodNode promise = new MethodNode(wanted.access(), name, type, null, null);
                node.methods.add(promise);
            } else if ((wanted.access() & Opcodes.ACC_STATIC) != 0 || !shapes.isDone(above(), name + type)) {
                int access = wanted.access() & (VISIBLE | Opcodes.ACC_STATIC);
                node.methods.add(isDrawing(wanted) ? Stubs.drawing(access, name, type) : Stubs.method(node, isInterface, access, name, type));
            }
        }

        /** Functions of OpenGL and EGL are the same in Java and in C, but for how they take things. */
        private boolean isDrawing(ApiClass.Member method) {
            return DRAWING.matcher(api.name() + "." + method.name()).matches() && (method.access() & Opcodes.ACC_STATIC) != 0 && !method.type().contains("[Ljava/lang/String;");
        }

        /** A class that is not abstract has every method that its interfaces ask for. */
        private void keepPromises() {
            List<String> promised = new ArrayList<>();
            shapes.collectWanted(above(), promised);
            for (String each : promised) {
                String name = each.substring(0, each.indexOf('(')), type = each.substring(name.length());
                if (find(name, type) == null && !shapes.isDone(above(), each)) node.methods.add(Stubs.method(node, false, Opcodes.ACC_PUBLIC, name, type));
            }
        }

        /** It passes on what the class above takes too. */
        private MethodNode constructor(String type, int access, boolean said) {
            Type[] given = Type.getArgumentTypes(type);
            String best = null;
            int most = -1;
            for (String choice : shapes.constructors(node.superName, node.name)) {
                int same = 0;
                Type[] taken = Type.getArgumentTypes(choice);
                while (same < Math.min(taken.length, given.length) && taken[same].equals(given[same])) same++;
                // One that takes more than that gets nothing for the rest, which it may not expect.
                int points = taken.length == same ? 1000 + same : same;
                if (points > most) { best = choice; most = points; }
            }
            if (best == null) throw new IllegalStateException(node.superName + " has no constructor for " + node.name);
            return Stubs.constructor(node, access, type, best, said);
        }
    }
}
