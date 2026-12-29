package ddb.runtime;

import java.io.IOException;
import java.lang.invoke.MethodType;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Binds the native methods that the app declares to the ARM64 side. */
final class NativeBootstrap {
    private static final int MAX_BYTES = 32768;
    private static final int MAX_METHODS = 128;
    private static final int MAX_CLASSES = 32;
    private static final int MAX_CLASS_NAME = 240;
    private static final String CLASS = "[A-Za-z_$][A-Za-z0-9_$]*(?:/[A-Za-z_$][A-Za-z0-9_$]*)+";
    private static final Pattern OWNER = Pattern.compile(CLASS);
    private static final Pattern NAME = Pattern.compile("[A-Za-z_$][A-Za-z0-9_$]{0,63}");
    private static final Pattern SIMPLE_SHAPE = Pattern.compile("\\([IJZ]?\\)[VIJZ]");
    /** A method that takes one object of a class of the app. */
    private static final Pattern APP_SHAPE = Pattern.compile("\\(L(" + CLASS + ");\\)[VZ]");
    private static final Pattern SYSTEM_CLASS = Pattern.compile("(?:java|javax|jdk|sun|com/sun|android|ddb)/.*");
    /** The other methods that the bridge can call. It has a number for each. */
    private static final Set<String> SHAPES = new HashSet<>(Arrays.asList(
            "(Ljava/lang/String;)V", "(Ljava/lang/String;)Z", "(ILjava/lang/String;J)V",
            "(II)V", "(JJ)V", "(JJZ)V", "(IIII)V", "(JJJJ)V", "(Ljava/lang/Object;)V",
            "(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
            "(Landroid/view/Surface;)I", "(Landroid/view/Surface;)V", "(ILandroid/view/Surface;)V", "(ILandroid/view/Surface;)Z",
            "([B)V", "([I)V", "()[B", "()[I", "([B)[B", "([I)[I", "(Landroid/content/Context;)V",
            "(Landroid/content/res/AssetManager;)I", "(Landroid/content/res/AssetManager;)V",
            "()Ljava/lang/String;", "(Ljava/lang/String;)Ljava/lang/String;", "(JJJLjava/lang/String;)V", "(JJLjava/lang/String;)V",
            "(ILjava/lang/String;Ljava/lang/String;J)V"));

    private NativeBootstrap() { }

    private static native boolean bindGeneral(Class<?>[] owners, String plan);
    private static native boolean completeInstalled();

    static void finishInstalled() {
        if (!completeInstalled()) throw new IllegalStateException("the app's ARM64 side did not finish");
    }

    /** Binds what the launcher found in the app's classes, if the classes agree with it. */
    static void prepareGeneral(ClassLoader app, Path declarations) throws IOException, ClassNotFoundException {
        if (Files.size(declarations) > MAX_BYTES) throw new IllegalArgumentException("too many native declarations");
        List<String> owners = new ArrayList<>();
        String plan = plan(app, Files.readAllLines(declarations), owners);
        Class<?>[] classes = new Class<?>[owners.size()];
        for (int i = 0; i < classes.length; i++) classes[i] = load(app, owners.get(i));
        if (!bindGeneral(classes, plan)) throw new IllegalStateException("the app's native methods could not be bound");
    }

    /**
     * What the bridge is told: the number of classes and of methods, the classes, and for each
     * method the number of its class, if it is static, its name and its shape. Each line that this
     * is made from has CLASS, NAME, SHAPE and S or I with tabs between them.
     */
    static String plan(ClassLoader app, List<String> lines, List<String> owners) throws ClassNotFoundException {
        Set<String> declared = new TreeSet<>(lines);
        if (declared.isEmpty() || declared.size() != lines.size() || declared.size() > MAX_METHODS)
            throw new IllegalArgumentException("no, too many or repeated native declarations");
        Set<String> classes = new TreeSet<>();
        Set<String> found = new HashSet<>();
        for (String line : declared) {
            String[] fields = line.split("\t", -1);
            if (fields.length != 4 || fields[0].length() > MAX_CLASS_NAME || !OWNER.matcher(fields[0]).matches()
                    || !NAME.matcher(fields[1]).matches() || !isSupported(fields[2]) || !fields[3].matches("[SI]"))
                throw new IllegalArgumentException("unsupported native declaration " + line.replace('\t', ' '));
            if (classes.add(fields[0])) addNative(load(app, fields[0]), fields[0], found);
        }
        if (!found.containsAll(declared)) throw new IllegalArgumentException("native declaration that its class does not have");
        for (String line : declared) {
            String argument = appClass(line.split("\t")[2]);
            if (argument != null) classes.add(argument);
        }
        if (classes.size() > MAX_CLASSES) throw new IllegalArgumentException("too many classes with native methods");
        owners.addAll(classes);

        StringBuilder plan = new StringBuilder();
        plan.append(owners.size()).append(' ').append(declared.size()).append('\n');
        for (String owner : owners) plan.append(owner).append('\n');
        for (String line : declared) {
            String[] fields = line.split("\t");
            plan.append(owners.indexOf(fields[0])).append(' ').append(fields[3]).append(' ')
                    .append(fields[1]).append(' ').append(fields[2]).append('\n');
        }
        return plan.toString();
    }

    private static Class<?> load(ClassLoader app, String name) throws ClassNotFoundException {
        Class<?> type = Class.forName(name.replace('/', '.'), false, app);
        if (type.getClassLoader() != app) throw new IllegalArgumentException(name + " is not a class of the app");
        return type;
    }

    private static void addNative(Class<?> type, String name, Set<String> found) {
        for (Method method : type.getDeclaredMethods()) {
            if (!Modifier.isNative(method.getModifiers())) continue;
            String shape = MethodType.methodType(method.getReturnType(), method.getParameterTypes()).toMethodDescriptorString();
            found.add(name + "\t" + method.getName() + "\t" + shape + "\t" + (Modifier.isStatic(method.getModifiers()) ? "S" : "I"));
        }
    }

    static boolean isSupported(String shape) {
        return SIMPLE_SHAPE.matcher(shape).matches() || SHAPES.contains(shape) || appClass(shape) != null;
    }

    /** The app's own class that a method takes, if it is of that shape. */
    private static String appClass(String shape) {
        Matcher matcher = APP_SHAPE.matcher(shape);
        if (!matcher.matches()) return null;
        String name = matcher.group(1);
        return name.length() > MAX_CLASS_NAME || SYSTEM_CLASS.matcher(name).matches() ? null : name;
    }
}
