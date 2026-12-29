import java.lang.invoke.MethodType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import jdk.internal.org.objectweb.asm.Opcodes;
import jdk.internal.org.objectweb.asm.tree.ClassNode;

/** What every class offers: DroidBridge's own, those of the list, and Java's. Its own come first. */
final class Shapes {
    /** The methods have their name and type together, as in {@code run()V}. */
    record Shape(String above, List<String> interfaces, boolean isInterface, Map<String, Integer> methods) {
        List<String> parents() {
            List<String> all = new ArrayList<>(interfaces);
            if (above != null) all.add(0, above);
            return all;
        }
    }

    private final Map<String, ClassNode> own;
    private final Map<String, ApiClass> listed;
    private final Map<String, Shape> known = new HashMap<>();

    Shapes(Map<String, ClassNode> own, Map<String, ApiClass> listed) {
        this.own = own;
        this.listed = listed;
    }

    Shape of(String name) {
        Shape found = known.get(name);
        if (found == null) known.put(name, found = find(name));
        return found;
    }

    private Shape find(String name) {
        Map<String, Integer> methods = new LinkedHashMap<>();
        ClassNode ours = own.get(name);
        if (ours != null) {
            ours.methods.forEach(method -> methods.put(method.name + method.desc, method.access));
            return new Shape(ours.superName, ours.interfaces, (ours.access & Opcodes.ACC_INTERFACE) != 0, methods);
        }
        ApiClass api = listed.get(name);
        if (api != null && !name.startsWith("java/")) {
            api.methods().forEach(method -> methods.put(method.name() + method.type(), method.access()));
            return new Shape(api.above(), api.interfaces(), (api.access() & Opcodes.ACC_INTERFACE) != 0, methods);
        }
        Class<?> java;
        try {
            java = Class.forName(name.replace('/', '.'), false, ClassLoader.getPlatformClassLoader());
        } catch (ClassNotFoundException missing) {
            throw new IllegalArgumentException("no class " + name, missing);
        }
        for (Method method : java.getDeclaredMethods())
            methods.put(method.getName() + MethodType.methodType(method.getReturnType(), method.getParameterTypes()).toMethodDescriptorString(), method.getModifiers());
        for (Constructor<?> constructor : java.getDeclaredConstructors())
            methods.put("<init>" + MethodType.methodType(void.class, constructor.getParameterTypes()).toMethodDescriptorString(), constructor.getModifiers());
        return new Shape(java.getSuperclass() == null ? null : java.getSuperclass().getName().replace('.', '/'),
                Arrays.stream(java.getInterfaces()).map(each -> each.getName().replace('.', '/')).toList(), java.isInterface(), methods);
    }

    /** The types of those that a class below may call, when everything is added. */
    Set<String> constructors(String name, String below) {
        Set<String> all = new LinkedHashSet<>();
        boolean sameFolder = name.substring(0, name.lastIndexOf('/')).equals(below.substring(0, below.lastIndexOf('/')));
        of(name).methods.forEach((method, access) -> { if (method.startsWith("<init>") && (access & (Opcodes.ACC_PUBLIC | Opcodes.ACC_PROTECTED)) != 0) all.add(method.substring("<init>".length())); });
        if (own.containsKey(name) && listed.containsKey(name))
            for (ApiClass.Member method : listed.get(name).methods()) if (method.name().equals("<init>")) all.add(method.type());
        if (all.isEmpty() && sameFolder)
            of(name).methods.forEach((method, access) -> { if (method.startsWith("<init>") && (access & Opcodes.ACC_PRIVATE) == 0) all.add(method.substring("<init>".length())); });
        // Every class that is new has this one.
        if (!own.containsKey(name) && listed.containsKey(name) && !name.startsWith("java/")) all.add("()V");
        return all;
    }

    /** Whether one of these, or what is above them, has the method with something in it. */
    boolean isDone(List<String> classes, String method) {
        for (String name : classes) {
            Shape shape = of(name);
            Integer access = shape.methods.get(method);
            if (access != null && (access & (Opcodes.ACC_ABSTRACT | Opcodes.ACC_PRIVATE)) == 0 || isDone(shape.parents(), method)) return true;
        }
        return false;
    }

    /** Add every method that one of these classes, or what is above them, wants others to have. */
    void collectWanted(List<String> classes, List<String> all) {
        for (String name : classes) {
            Shape shape = of(name);
            shape.methods.forEach((method, access) -> { if ((access & Opcodes.ACC_ABSTRACT) != 0 && !all.contains(method)) all.add(method); });
            collectWanted(shape.parents(), all);
        }
    }

    boolean isA(String name, String wanted) {
        return name.equals(wanted) || of(name).parents().stream().anyMatch(above -> isA(above, wanted));
    }
}
