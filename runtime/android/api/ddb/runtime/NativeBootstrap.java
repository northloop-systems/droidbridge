package ddb.runtime;

import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Set;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.charset.StandardCharsets;
import java.io.IOException;
import java.util.regex.Pattern;
import java.util.regex.Matcher;

/** Binds the native methods that the app declares. */
final class NativeBootstrap {
    private static native boolean bindGeneral(Class<?>[] owners, String declarationPlan);
    private static native boolean completeInstalled();

    /** Verify exact signed DEX declaration inventory against actual classes,
     *  not a synthetic Activity owner or class names guessed by the worker. */
    static void prepareGeneral(ClassLoader loader, Path inventory) throws IOException, ClassNotFoundException {
        if (Files.size(inventory) > 32768) throw new IllegalArgumentException("native declaration inventory budget");
        List<String> lines = Files.readAllLines(inventory, StandardCharsets.UTF_8);
        Set<String> expected = new TreeSet<>(lines);
        if (expected.isEmpty() || expected.size() != lines.size() || expected.size() > 128)
            throw new IllegalArgumentException("invalid native declaration inventory size");
        Set<String> nativeNames = new TreeSet<>();
        Set<String> names = new TreeSet<>();
        for (String line : expected) {
            String[] fields = line.split("\t", -1);
            if (fields.length != 4 || !fields[0].matches("[A-Za-z_$][A-Za-z0-9_$]*(/[A-Za-z_$][A-Za-z0-9_$]*)+")
                    || fields[0].length() > 240 || !fields[1].matches("[A-Za-z_$][A-Za-z0-9_$]{0,63}")
                    || !supportedDescriptor(fields[2]) || !fields[3].matches("[SI]")) {
                throw new IllegalArgumentException("unsupported native declaration inventory entry");
            }
            nativeNames.add(fields[0]);
            names.add(fields[0]);
            String reference = appReferenceClass(fields[2]);
            if (reference != null) names.add(reference);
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
            if (!nativeNames.contains(owner)) continue;
            for (Method method : clazz.getDeclaredMethods()) {
                int flags = method.getModifiers();
                if (!Modifier.isNative(flags)) continue;
                Class<?>[] args = method.getParameterTypes();
                String raw = java.lang.invoke.MethodType.methodType(method.getReturnType(), args).toMethodDescriptorString();
                if (!expected.contains(owner + "\t" + method.getName() + "\t" + raw + "\t"
                        + (Modifier.isStatic(flags) ? "S" : "I"))) continue;
                if (args.length > 4) throw new IllegalArgumentException("unsupported JNI argument list");
                StringBuilder descriptor = new StringBuilder("(");
                for (Class<?> arg : args) descriptor.append(typeDescriptor(arg, false, loader));
                String signature = descriptor.append(')').append(typeDescriptor(method.getReturnType(), true, loader)).toString();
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
            case "(Landroid/content/Context;)V":
            case "(Landroid/content/res/AssetManager;)I": case "(Landroid/content/res/AssetManager;)V":
            case "()Ljava/lang/String;": case "(Ljava/lang/String;)Ljava/lang/String;":
            case "(JJJLjava/lang/String;)V": case "(JJLjava/lang/String;)V":
            case "(ILjava/lang/String;Ljava/lang/String;J)V":
                return true;
            default: return appReferenceClass(signature) != null;
        }
    }

    private static final Pattern APP_REFERENCE = Pattern.compile(
            "\\(L([A-Za-z_$][A-Za-z0-9_$]*(?:/[A-Za-z_$][A-Za-z0-9_$]*)+);\\)[VZ]");
    private static String appReferenceClass(String signature) {
        Matcher matcher = APP_REFERENCE.matcher(signature);
        if (!matcher.matches()) return null;
        String name = matcher.group(1);
        if (name.length() > 240 || name.startsWith("java/") || name.startsWith("javax/")
                || name.startsWith("jdk/") || name.startsWith("sun/") || name.startsWith("com/sun/")
                || name.startsWith("android/") || name.startsWith("ddb/")) return null;
        return name;
    }

    private static String typeDescriptor(Class<?> type, boolean result, ClassLoader loader) {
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
        if (!result && type == android.content.Context.class) return "Landroid/content/Context;";
        if (!result && type == android.content.res.AssetManager.class) return "Landroid/content/res/AssetManager;";
        if (!result && type.getClassLoader() == loader && !type.isArray() && !type.isPrimitive()) {
            String descriptor = "L" + type.getName().replace('.', '/') + ";";
            if (appReferenceClass("(" + descriptor + ")V") != null) return descriptor;
        }
        throw new IllegalArgumentException("unsupported JNI type: " + type.getName());
    }

    static void finishInstalled() {
        if (!completeInstalled()) throw new IllegalStateException("installed native session did not finish");
    }

    private NativeBootstrap() { }
}
