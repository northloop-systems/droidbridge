package ddb.runtime;

import android.app.Activity;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.HashSet;
import java.util.Set;

/** Reflects bounded native declarations on the admitted Activity. */
final class NativeBootstrap {
    // Each field identifies a validated declaration or is empty. Caller's
    // actual receiver supplies the class and loader, never a guest pointer.
    private static native boolean bind(Activity receiver, String className, String declarations);

    static void prepare(Activity receiver) {
        String[] names = new String[4];
        Set<String> unique = new HashSet<>();
        for (Method method : receiver.getClass().getDeclaredMethods()) {
            if (!Modifier.isNative(method.getModifiers())) continue;
            Class<?>[] args = method.getParameterTypes();
            Class<?> result = method.getReturnType();
            int slot = -1;
            if (result == int.class && args.length == 2 && args[0] == int.class && args[1] == String.class) slot = 0;
            if (result == int.class && args.length == 0) slot = 1;
            if (result == int.class && args.length == 1 && args[0] == int.class) slot = 2;
            if (result == void.class && args.length == 0) slot = 3;
            if (!Modifier.isStatic(method.getModifiers()) || slot < 0 || names[slot] != null
                    || !unique.add(method.getName())) {
                throw new IllegalArgumentException("unsupported or ambiguous JNI declaration");
            }
            names[slot] = method.getName();
        }
        if (names[0] == null) throw new IllegalArgumentException("missing authored frame entry declaration");
        for (int i = 0; i < names.length; i++) if (names[i] == null) names[i] = "-";
        if (!bind(receiver, receiver.getClass().getName().replace('.', '/'), String.join(",", names))) {
            throw new IllegalStateException("admitted native registration failed");
        }
    }

    private NativeBootstrap() { }
}
