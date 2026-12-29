package ddb.runtime;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.ReentrantLock;
import java.util.regex.Pattern;

/** Loads the app's libraries, and connects its native methods with what they have. */
final class Libraries {
    private static final Pattern FILE = Pattern.compile("lib[A-Za-z0-9_.+-]+\\.so");

    private static final long LONGEST = 60;
    private static final ReentrantLock LOADING = new ReentrantLock();

    private static ClassLoader app;
    /** Class, name and shape of each native method that no library had yet. */
    private static List<String[]> missing;
    private static final Set<String> LOADED = new HashSet<>();

    private Libraries() { }

    /** Before any class of the app runs. Each line of the file has CLASS, NAME and SHAPE with tabs between them. */
    static void configure(ClassLoader loader, Path methods) throws IOException {
        app = loader;
        missing = new ArrayList<>();
        for (String line : Files.readAllLines(methods)) {
            String[] fields = line.split("\t", -1);
            if (fields.length != 3) throw new IllegalArgumentException("not a native method: " + line);
            missing.add(fields);
        }
    }

    /** A library may load others while it gets ready, in the same thread. */
    static void load(String file) { load(NativeLoad.LIBRARY_FOLDER, file); }
    static void load(String folder, String file) {
        LOADING.lock();
        try {
            loadNow(folder, file);
        } finally {
            LOADING.unlock();
        }
    }

    /**
     * Loading takes much longer here than on a phone. An app that does it in another thread may count on it
     * being done when its Activity starts. That it never ends is unlikely, but nobody should wait for it then.
     */
    static void settle() {
        try {
            if (LOADING.tryLock(LONGEST, TimeUnit.SECONDS)) LOADING.unlock();
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
        }
    }

    private static void loadNow(String folder, String file) {
        if (!FILE.matcher(file).matches()) throw new UnsatisfiedLinkError("the app has no library " + file);
        if (!LOADED.add(file)) return;
        String why;
        try {
            why = Calls.load(folder + "/" + file);
        } catch (Throwable failure) {
            LOADED.remove(file);
            throw failure;
        }
        if (why != null) {
            LOADED.remove(file);
            throw new UnsatisfiedLinkError(why);
        }
        bind();
    }

    private static void bind() {
        Map<String, Class<?>> classes = new HashMap<>();
        for (Iterator<String[]> each = missing.iterator(); each.hasNext();) {
            String[] method = each.next();
            long address = Calls.address(symbols(method[0], method[1], method[2]));
            if (address == 0) continue;
            each.remove();
            try {
                Class<?> owner = classes.get(method[0]);
                if (owner == null) {
                    owner = Class.forName(method[0].replace('/', '.'), false, app);
                    classes.put(method[0], owner);
                }
                if (Calls.bind(owner, method[1], method[2], address)) continue;
                System.err.println("DDB no native method " + String.join(" ", method));
            } catch (ClassNotFoundException | LinkageError unusable) {
                // Only an app that uses this class needs it.
                System.err.println("DDB native method " + String.join(" ", method) + ": " + unusable);
            }
        }
    }

    /** The two names that JNI has for a method, each with a zero after it. */
    static String symbols(String owner, String name, String shape) {
        String brief = "Java_" + mangle(owner) + "_" + mangle(name);
        return brief + "\0" + brief + "__" + mangle(shape.substring(1, shape.indexOf(')'))) + "\0";
    }

    private static String mangle(String text) {
        StringBuilder out = new StringBuilder();
        for (char letter : text.toCharArray()) {
            if (letter == '/') out.append('_');
            else if (letter == '_') out.append("_1");
            else if (letter == ';') out.append("_2");
            else if (letter == '[') out.append("_3");
            else if (letter < 128 && Character.isLetterOrDigit(letter)) out.append(letter);
            else out.append(String.format("_0%04x", (int) letter));
        }
        return out.toString();
    }
}
