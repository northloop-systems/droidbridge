package ddb.runtime;

import android.content.SharedPreferences;
import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;

public final class StorageTest {
    private static final String PKG = "test.storage";
    private static final Path ROOT = Paths.get(System.getProperty("ddb.dataRoot"));
    private interface Action { void run() throws Exception; }

    private static void expect(Class<? extends Exception> type, Action action) throws Exception {
        try { action.run(); }
        catch (Exception e) {
            if (type.isInstance(e)) return;
            throw e;
        }
        throw new AssertionError("expected " + type);
    }

    private static void require(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    private static void files(AppStorage app) throws Exception {
        Path files = app.getFilesDir().toPath();
        Path cache = app.getCacheDir().toPath();
        require(!files.equals(cache));
        for (Path dir : Arrays.asList(ROOT, ROOT.resolve(PKG), files, cache))
            require(PosixFilePermissions.toString(Files.getPosixFilePermissions(dir)).equals("rwx------"));
        for (String name : Arrays.asList("", ".", "..", "../escape", "/etc/passwd", "a/b", "a\\b", "a\0b")) {
            expect(IllegalArgumentException.class, () -> app.openFileInput(name));
            expect(IllegalArgumentException.class, () -> app.openFileOutput(name, 0));
            expect(IllegalArgumentException.class, () -> app.getSharedPreferences(name, 0));
        }
        expect(SecurityException.class, () -> app.openFileOutput("x", 1));
        expect(SecurityException.class, () -> app.getSharedPreferences("x", 4));
        expect(FileNotFoundException.class, () -> app.openFileInput("missing"));
        Path data = files.resolve("data");
        try (FileOutputStream out = app.openFileOutput("data", 0)) {
            out.write(1);
            require(!Files.exists(data));
        }
        require(PosixFilePermissions.toString(Files.getPosixFilePermissions(data)).equals("rw-------"));
        try (FileInputStream old = app.openFileInput("data")) {
            try (FileOutputStream out = app.openFileOutput("data", 0)) {
                out.write(2);
                require(Files.readAllBytes(data)[0] == 1);
            }
            require(old.read() == 1 && Files.readAllBytes(data)[0] == 2);
        }
        FileOutputStream failed = app.openFileOutput("data", 0);
        failed.write(3);
        Files.setPosixFilePermissions(data, PosixFilePermissions.fromString("rw-r--r--"));
        expect(IOException.class, failed::close);
        expect(FileNotFoundException.class, () -> app.openFileInput("data"));
        require(Files.readAllBytes(data)[0] == 2);
        Files.setPosixFilePermissions(data, PosixFilePermissions.fromString("rw-------"));
        Path link = files.resolve("link");
        Files.createSymbolicLink(link, data);
        expect(FileNotFoundException.class, () -> app.openFileOutput("link", 0));
        expect(FileNotFoundException.class, () -> app.openFileInput("link"));
        Files.delete(link);
        Files.createLink(link, data);
        expect(FileNotFoundException.class, () -> app.openFileInput("link"));
        Files.delete(link);
        FileOutputStream pending = app.openFileOutput("data", 0);
        pending.write(99);
        Path moved = files.resolveSibling("moved");
        Files.move(files, moved);
        Files.createSymbolicLink(files, cache);
        Path decoy;
        try (java.util.stream.Stream<Path> entries = Files.list(moved)) {
            decoy = cache.resolve(entries.filter(path -> !path.equals(moved.resolve("data")))
                    .findFirst().get().getFileName());
        }
        Files.createFile(decoy);
        expect(IOException.class, pending::close);
        require(Files.exists(decoy) && !Files.exists(cache.resolve("data")));
        Files.delete(decoy);
        Files.delete(files);
        Files.move(moved, files);
        Files.delete(cache);
        Files.createSymbolicLink(cache, files);
        expect(UncheckedIOException.class, app::getCacheDir);
        Files.delete(cache);
        require(app.getCacheDir().isDirectory());
        try (java.util.stream.Stream<Path> entries = Files.list(files)) {
            require(entries.count() == 1);
        }
    }

    private static void preferences(AppStorage app) throws Exception {
        SharedPreferences p = app.getSharedPreferences("prefs", 0);
        List<String> events = new ArrayList<>();
        SharedPreferences.OnSharedPreferenceChangeListener listener = (source, key) -> events.add(key);
        p.registerOnSharedPreferenceChangeListener(listener);
        SharedPreferences.Editor editor = p.edit().putInt("i", 7);
        require(!p.contains("i") && editor.commit());
        expect(ClassCastException.class, () -> p.getLong("i", 0));
        editor.putString("gone", "x").putString("gone", null).remove("i").apply();
        require(!p.contains("i") && !p.contains("gone"));
        require(events.equals(Arrays.asList("i", "i")));
        p.unregisterOnSharedPreferenceChangeListener(listener);
        Set<String> set = new HashSet<>(Arrays.asList("a", "b"));
        editor.putStringSet("set", set).putLong("l", Long.MAX_VALUE).clear()
                .putFloat("f", 1.25f).putBoolean("b", true).putString("s", "hi\0世界").apply();
        set.clear();
        p.getAll().clear();
        require(p.getStringSet("set", null).size() == 2);
        require(app.getSharedPreferences("other", 0).getAll().isEmpty());
        Path path = ROOT.resolve(PKG).resolve("shared_prefs/blocked");
        SharedPreferences blocked = app.getSharedPreferences("blocked", 0);
        require(blocked.edit().putInt("v", 1).commit());
        Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("r--------"));
        require(!blocked.edit().putInt("v", 2).commit() && blocked.getInt("v", 0) == 2);
        Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("rw-------"));
        Files.createSymbolicLink(path.resolveSibling("unsafe"), path);
        expect(UncheckedIOException.class, () -> app.getSharedPreferences("unsafe", 0));
        Files.write(path.resolveSibling("broken"), new byte[]{1});
        expect(UncheckedIOException.class, () -> app.getSharedPreferences("broken", 0));
        editor.putInt("last", 1).apply();
        editor.putInt("last", 2).apply();
    }

    public static void main(String[] args) throws Exception {
        SharedPreferences retained;
        FileInputStream reader;
        FileOutputStream writer;
        try (AppStorage app = new AppStorage(PKG)) {
            files(app);
            preferences(app);
            reader = app.openFileInput("data");
            writer = app.openFileOutput("data", 0);
            writer.write(77);
            retained = app.getSharedPreferences("prefs", 0);
        }
        expect(IllegalStateException.class, retained::edit);
        expect(IOException.class, reader::read);
        expect(IOException.class, () -> writer.write(1));
        require(Files.readAllBytes(ROOT.resolve(PKG).resolve("files/data"))[0] == 2);
        try (AppStorage next = new AppStorage(PKG); AppStorage other = new AppStorage("other.app")) {
            SharedPreferences p = next.getSharedPreferences("prefs", 0);
            require(p.getInt("last", 0) == 2 && p.getLong("l", 0) == Long.MAX_VALUE
                    && p.getFloat("f", 0) == 1.25f && p.getBoolean("b", false)
                    && "hi\0世界".equals(p.getString("s", null)) && p.getStringSet("set", null).size() == 2);
            require(next.getSharedPreferences("blocked", 0).getInt("v", 0) == 1);
            require(other.getSharedPreferences("prefs", 0).getAll().isEmpty());
            expect(FileNotFoundException.class, () -> other.openFileInput("data"));
        }
        Files.createSymbolicLink(ROOT.resolve("bad.app"), ROOT.resolve(PKG));
        try (AppStorage bad = new AppStorage("bad.app")) {
            expect(UncheckedIOException.class, bad::getFilesDir);
        }
        System.out.println("Storage isolation, atomicity, preferences and failure cases verified");
    }
}
