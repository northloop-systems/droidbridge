package ddb.runtime;

import android.app.Activity;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.HashSet;
import java.util.Set;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.charset.StandardCharsets;
import java.io.IOException;

/** Reflects bounded native declarations on the admitted Activity. */
final class NativeBootstrap {
    // Each field identifies a validated declaration or is empty. Caller's
    // actual receiver supplies the class and loader, never a guest pointer.
    private static native boolean bind(Activity receiver, String className, String declarations);

    private static native boolean bindInstalledClass(Class<?> admitted, String className, String declarations);
    private static native boolean bindGeneral(Class<?>[] owners, String declarationPlan);
    private static native boolean completeInstalled();

    static void prepare(Activity receiver) { prepare(receiver, false); }

    static void prepareInstalled(Activity receiver) { prepare(receiver, true); }

    static void prepareInstalledClass(Class<?> admitted) {
        if (!Activity.class.isAssignableFrom(admitted))
            throw new IllegalArgumentException("admitted native owner must be Activity");
        String declarations = declarations(admitted, true);
        if (!bindInstalledClass(admitted, admitted.getName().replace('.', '/'), declarations))
            throw new IllegalStateException("admitted native class registration failed");
    }

    /** Verify exact signed DEX declaration inventory against actual classes,
     *  not a synthetic Activity owner or class names guessed by the worker. */
    static void prepareGeneral(ClassLoader loader, Path inventory) throws IOException, ClassNotFoundException {
        if (Files.size(inventory) > 32768) throw new IllegalArgumentException("native declaration inventory budget");
        List<String> lines = Files.readAllLines(inventory, StandardCharsets.UTF_8);
        Set<String> expected = new TreeSet<>(lines);
        if (expected.isEmpty() || expected.size() != lines.size() || expected.size() > 128)
            throw new IllegalArgumentException("invalid native declaration inventory size");
        Set<String> names = new TreeSet<>();
        for (String line : expected) {
            String[] fields = line.split("\t", -1);
            if (fields.length != 4 || !fields[0].matches("[A-Za-z_$][A-Za-z0-9_$]*(/[A-Za-z_$][A-Za-z0-9_$]*)+")
                    || fields[0].length() > 240 || !fields[1].matches("[A-Za-z_$][A-Za-z0-9_$]{0,63}")
                    || !supportedDescriptor(fields[2]) || !fields[3].matches("[SI]")) {
                throw new IllegalArgumentException("unsupported native declaration inventory entry");
            }
            names.add(fields[0]);
        }
        if (names.size() > 32) throw new IllegalArgumentException("native class count exceeds budget");
        List<String> owners = new ArrayList<>(names);
        Class<?>[] classes = new Class<?>[owners.size()];
        Set<String> actual = new TreeSet<>();
        for (int index = 0; index < classes.length; index++) {
            String owner = owners.get(index);
            Class<?> clazz = Class.forName(owner.replace('/', '.'), false, loader);
            if (clazz.getClassLoader() != loader)
                throw new IllegalArgumentException("native declaration class escaped admitted loader");
            classes[index] = clazz;
            for (Method method : clazz.getDeclaredMethods()) {
                int flags = method.getModifiers();
                if (!Modifier.isNative(flags)) continue;
                Class<?>[] args = method.getParameterTypes();
                if (args.length > 4) throw new IllegalArgumentException("unsupported JNI argument list");
                StringBuilder descriptor = new StringBuilder("(");
                for (Class<?> arg : args) descriptor.append(typeDescriptor(arg, false));
                String signature = descriptor.append(')').append(typeDescriptor(method.getReturnType(), true)).toString();
                if (!supportedDescriptor(signature)) throw new IllegalArgumentException("unsupported JNI signature: " + signature);
                actual.add(owner + "\t" + method.getName() + "\t" + signature + "\t"
                        + (Modifier.isStatic(flags) ? "S" : "I"));
            }
        }
        if (!actual.equals(expected)) throw new IllegalArgumentException("signed native declaration inventory mismatch");
        StringBuilder plan = new StringBuilder();
        plan.append(owners.size()).append(' ').append(actual.size()).append('\n');
        for (String owner : owners) plan.append(owner).append('\n');
        for (String entry : actual) {
            String[] fields = entry.split("\t", -1);
            plan.append(owners.indexOf(fields[0])).append(' ').append(fields[3]).append(' ')
                    .append(fields[1]).append(' ').append(fields[2]).append('\n');
        }
        if (!bindGeneral(classes, plan.toString()))
            throw new IllegalStateException("admitted multi-class native registration failed");
    }

    private static boolean supportedDescriptor(String signature) {
        if (signature.matches("\\([IJZ]?\\)[VIJZ]")) return true;
        switch (signature) {
            case "(Ljava/lang/String;)V": case "(Ljava/lang/String;)Z": case "(ILjava/lang/String;J)V":
            case "(II)V": case "(JJ)V": case "(JJZ)V": case "(Ljava/lang/Object;)V":
            case "(IIII)V": case "(JJJJ)V":
            case "(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;":
            case "(Landroid/view/Surface;)I": case "(Landroid/view/Surface;)V":
            case "(ILandroid/view/Surface;)V": case "(ILandroid/view/Surface;)Z":
            case "([B)V": case "([I)V": case "()[B": case "()[I": case "([B)[B": case "([I)[I":
            case "(Landroid/content/res/AssetManager;)I": case "(Landroid/content/res/AssetManager;)V":
            case "()Ljava/lang/String;": case "(Ljava/lang/String;)Ljava/lang/String;":
            case "(JJJLjava/lang/String;)V": case "(JJLjava/lang/String;)V":
            case "(ILjava/lang/String;Ljava/lang/String;J)V":
                return true;
            default: return false;
        }
    }

    private static String typeDescriptor(Class<?> type, boolean result) {
        if (type == int.class) return "I";
        if (type == long.class) return "J";
        if (type == boolean.class) return "Z";
        if (result && type == void.class) return "V";
        if (type == byte[].class) return "[B";
        if (type == int[].class) return "[I";
        if (type == String.class) return "Ljava/lang/String;";
        if (type == Object.class) return "Ljava/lang/Object;";
        if (!result && type == Class.class) return "Ljava/lang/Class;";
        if (!result && type == Method.class) return "Ljava/lang/reflect/Method;";
        if (!result && type == Object[].class) return "[Ljava/lang/Object;";
        if (!result && type == android.view.Surface.class) return "Landroid/view/Surface;";
        if (!result && type == android.content.res.AssetManager.class) return "Landroid/content/res/AssetManager;";
        throw new IllegalArgumentException("unsupported JNI primitive type: " + type.getName());
    }

    static void finishInstalled() {
        if (!completeInstalled()) throw new IllegalStateException("installed native session did not finish");
    }

    private static void prepare(Activity receiver, boolean installed) {
        Class<?> admitted = receiver.getClass();
        if (!bind(receiver, admitted.getName().replace('.', '/'), declarations(admitted, installed)))
            throw new IllegalStateException("admitted native registration failed");
    }

    private static String declarations(Class<?> admitted, boolean installed) {
        String[] names = new String[4];
        Set<String> unique = new HashSet<>();
        for (Method method : admitted.getDeclaredMethods()) {
            if (!Modifier.isNative(method.getModifiers())) continue;
            Class<?>[] args = method.getParameterTypes();
            Class<?> result = method.getReturnType();
            int slot = -1;
            if (result == int.class && args.length == 2 && args[0] == int.class && args[1] == String.class) slot = 0;
            if (result == int.class && args.length == 0) slot = 1;
            if (result == int.class && args.length == 1 && args[0] == int.class) slot = 2;
            if (result == void.class && args.length == 0) slot = 3;
            if (!Modifier.isStatic(method.getModifiers()) || slot < 0 || (installed && slot == 0) || names[slot] != null
                    || !unique.add(method.getName())) {
                throw new IllegalArgumentException("unsupported or ambiguous JNI declaration");
            }
            names[slot] = method.getName();
        }
        if (!installed && names[0] == null) throw new IllegalArgumentException("missing authored frame entry declaration");
        if (installed && unique.isEmpty()) throw new IllegalArgumentException("missing installed native declaration");
        for (int i = 0; i < names.length; i++) if (names[i] == null) names[i] = "-";
        return String.join(",", names);
    }

    private NativeBootstrap() { }
}
