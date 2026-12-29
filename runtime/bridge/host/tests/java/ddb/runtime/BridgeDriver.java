package ddb.runtime;

import android.app.Activity;
import android.content.res.AssetManager;
import android.view.Surface;
import ddb.assets.AssetBackend;
import java.io.File;
import java.io.FileNotFoundException;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

/** Starts the bridge as the launcher does and calls native methods of game.Natives.
 *  Arguments: BRIDGE CLASSES DECLARATIONS CALL ... Standard output belongs to the bridge. */
public final class BridgeDriver {
    private static ClassLoader app;
    private static final Object[] last = new Object[1];
    private static AssetManager assets;
    private static Activity activity;
    private static Surface surface;

    private static Object field(Class<?> type, String name, Object of) throws Exception {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(of);
    }
    private static AssetManager manager() {
        return new AssetManager(new AssetBackend() {
            @Override public AssetFile open(String path) throws FileNotFoundException { throw new FileNotFoundException(path); }
            @Override public String[] list(String path) { return new String[0]; }
            @Override public void close() { }
        });
    }
    private static Surface window(int width, int height) throws Exception {
        Method acquire = Surface.class.getDeclaredMethod("acquire", int.class, int.class);
        acquire.setAccessible(true);
        return (Surface) acquire.invoke(null, width, height);
    }
    /** What ManagedProcess does before it starts the app. */
    @SuppressWarnings("unchecked")
    private static void prepare() throws Exception {
        assets = manager();
        activity = new Activity();
        surface = window(640, 480);
        ((ThreadLocal<Object>) field(ManagedProcess.class, "CURRENT_ASSETS", null)).set(assets);
        Class<?> type = Class.forName("ddb.runtime.ManagedProcess$ProcessContext");
        Constructor<?> constructor = type.getDeclaredConstructors()[0];
        constructor.setAccessible(true);
        Object context = constructor.newInstance(null, app, assets, null);
        Field current = type.getDeclaredField("activity");
        current.setAccessible(true);
        current.set(context, activity);
        ((ThreadLocal<Object>) field(ManagedProcess.class, "CURRENT_CONTEXT", null)).set(context);
    }

    private static Object create(String name) throws Exception {
        return app.loadClass(name).getDeclaredConstructor().newInstance();
    }
    private static String text(String hex) {
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < hex.length(); i += 4) text.append((char) Integer.parseInt(hex.substring(i, i + 4), 16));
        return text.toString();
    }
    private static Object argument(String text, Object receiver) throws Exception {
        String[] parts = text.split(":", -1);
        String value = parts.length > 1 ? parts[1] : "";
        switch (parts[0]) {
            case "null": return null;
            case "i": return Integer.valueOf(value);
            case "j": return Long.valueOf(value);
            case "z": return Boolean.valueOf(value);
            case "text": return text(value);
            case "long": { char[] many = new char[Integer.parseInt(value)]; Arrays.fill(many, 'x'); return new String(many); }
            case "last": return last[0];
            case "self": return receiver;
            case "new": return create(value);
            case "surface": return surface;
            case "invalid": { Surface old = window(8, 8); old.release(); return old; }
            case "assets": return assets;
            case "stranger": return manager();
            case "activity": return activity;
            case "visitor": return new Activity();
            case "bytes": { byte[] bytes = new byte[Integer.parseInt(value)]; for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) (i * 100); return bytes; }
            case "ints": { int[] ints = new int[Integer.parseInt(value)]; for (int i = 0; i < ints.length; i++) ints[i] = i * -1000000; return ints; }
            case "class": return String.class;
            case "method": return String.class.getMethod("length");
            case "objects": { Object[] objects = new Object[Integer.parseInt(value)]; for (int i = 0; i < objects.length; i++) objects[i] = i == 1 ? null : "object " + i; return objects; }
            default: throw new IllegalArgumentException(text);
        }
    }
    private static String show(Object value, Object[] arguments) {
        for (int i = 0; value != null && i < arguments.length; i++) if (value == arguments[i]) return "argument " + i;
        if (value instanceof byte[]) return Arrays.toString((byte[]) value);
        if (value instanceof int[]) return Arrays.toString((int[]) value);
        if (value instanceof String) {
            StringBuilder hex = new StringBuilder("text:");
            for (char unit : ((String) value).toCharArray()) hex.append(String.format("%04x", (int) unit));
            return hex.toString();
        }
        return String.valueOf(value);
    }

    private static void call(String command) throws Exception {
        String[] words = command.split(" ");
        switch (words[0]) {
            case "gc": System.gc(); return;
            // While a call is on its way.
            case "release-after": {
                Path sign = Paths.get(words[1]);
                Thread other = new Thread(() -> {
                    try { while (!Files.exists(sign)) Thread.sleep(5); } catch (InterruptedException stop) { return; }
                    surface.release();
                    assets.close();
                    System.err.println("released");
                });
                other.setDaemon(true);
                other.start();
                return;
            }
            case "thread": {
                Thread other = new Thread(() -> { try { call(command.substring(7)); } catch (Exception failure) { failure.printStackTrace(); } });
                other.start();
                other.join();
                return;
            }
            case "finish": finish(); return;
            default:
        }
        Class<?> type = app.loadClass("game.Natives");
        for (Method method : type.getDeclaredMethods()) {
            if (!method.getName().equals(words[0])) continue;
            method.setAccessible(true);
            Object receiver = Modifier.isStatic(method.getModifiers()) ? null : words.length > 1 && words[1].equals("subclass") ? create("game.Sub") : create("game.Natives");
            int skip = words.length > 1 && words[1].equals("subclass") ? 2 : 1;
            Object[] arguments = new Object[words.length - skip];
            for (int i = 0; i < arguments.length; i++) last[0] = arguments[i] = argument(words[i + skip], receiver);
            Object result = method.invoke(receiver, arguments);
            StringBuilder line = new StringBuilder(words[0]).append(" = ").append(show(result, arguments));
            for (Object argument : arguments) if (argument instanceof byte[] || argument instanceof int[]) line.append(", now ").append(show(argument, new Object[0]));
            System.err.println(line);
            return;
        }
        throw new IllegalArgumentException(command);
    }
    private static void finish() {
        NativeBootstrap.finishInstalled();
        System.err.println("finished");
    }

    public static void main(String[] args) throws Exception {
        System.load(args[0]);
        try (URLClassLoader loader = new URLClassLoader(new URL[] {new File(args[1]).toURI().toURL()}, BridgeDriver.class.getClassLoader())) {
            app = loader;
            prepare();
            NativeBootstrap.prepareGeneral(app, Paths.get(args[2]));
            System.err.println("bound");
            for (int i = 3; i < args.length; i++) call(args[i]);
        }
    }
}
