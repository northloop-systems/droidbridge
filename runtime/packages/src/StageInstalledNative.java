import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.zip.CRC32;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * [--dynamic-module=LIBRARY ...] READER BUNDLE PACKAGE SIGNER ENTRY STAGE APK...:
 * puts the ARM64 libraries of the app into the empty folder STAGE, after checking its APKs. It
 * prints which of Android's libraries they need. ENTRY is the one that the app loads itself,
 * and the dynamic ones are those that it may open by name.
 */
public final class StageInstalledNative {
    private static final String DYNAMIC = "--dynamic-module=";
    private static final String FOLDER = "lib/" + InstallIdentity.ABI + "/";
    /** What the launcher also calls the entry. */
    private static final String ENTRY_ALIAS = "libddb_admitted_module.so";
    private static final int MAX_LIBRARIES = 32;
    private static final int MAX_FILES = 10000;
    private static final long MAX_LIBRARY_BYTES = 512L * 1024 * 1024;
    private static final long MAX_EXPANDED_BYTES = 512L * 1024 * 1024;

    /** These are always there. */
    private static final Set<String> SYSTEM = Set.of("libc.so", "libdl.so", "libm.so");
    /** DroidBridge has these. */
    private static final Set<String> SUPPORTED = Set.of("liblog.so", "libandroid.so", "libEGL.so", "libGLESv2.so",
            "libGLESv3.so", "libGLESv1_CM.so", "libOpenSLES.so", "libaaudio.so", "libmediandk.so", "libstdc++.so", "libz.so");
    /** Android has these too, and would never use an app's own instead. */
    private static final Set<String> UNSUPPORTED = Set.of("libOpenMAXAL.so", "libnativewindow.so",
            "libvulkan.so", "libjnigraphics.so", "libcamera2ndk.so");

    private record Library(Path file, long size, ElfLibrary elf) { }

    private final Path scratch;
    private final Map<String, Library> libraries = new TreeMap<>();
    private long libraryBytes;

    private StageInstalledNative(Path scratch) { this.scratch = scratch; }

    private static void require(boolean valid, String message) throws IOException {
        if (!valid) throw new IOException(message);
    }

    static boolean isAndroids(String library) {
        return SYSTEM.contains(library) || SUPPORTED.contains(library) || UNSUPPORTED.contains(library);
    }

    public static void main(String[] arguments) throws IOException {
        Set<String> dynamic = new TreeSet<>();
        int first = 0;
        while (first < arguments.length && arguments[first].startsWith(DYNAMIC)) {
            String name = arguments[first++].substring(DYNAMIC.length());
            require(dynamic.add(name), "repeated library");
        }
        List<String> rest = List.of(arguments).subList(first, arguments.length);
        if (rest.size() < 7) throw new IllegalArgumentException("Usage: [--dynamic-module=LIBRARY ...] READER BUNDLE PACKAGE SIGNER ENTRY STAGE APK...");
        for (String name : stage(Path.of(rest.get(0)), Path.of(rest.get(1)), rest.get(2), rest.get(3), rest.get(4), dynamic,
                Path.of(rest.get(5)).toAbsolutePath(), rest.subList(6, rest.size())))
            System.out.println("DDB runtime dependency: " + name);
    }

    /** The result is which of Android's libraries are needed. */
    static Set<String> stage(Path reader, Path bundle, String packageName, String signer, String entry, Set<String> dynamic,
                             Path stage, List<String> members) throws IOException {
        Set<String> wanted = new TreeSet<>(dynamic);
        require(wanted.add(entry) && wanted.size() <= MAX_LIBRARIES, "repeated or too many libraries");
        for (String name : wanted)
            require(ElfLibrary.isFileName(name) && !isAndroids(name) && !name.equals(ENTRY_ALIAS), "invalid library name " + name);
        Admission.checkBundle(bundle, members);
        require(isPrivate(stage) && isPrivate(stage.getParent()), "the stage must be a private folder");
        try (var files = Files.list(stage)) { require(files.findAny().isEmpty(), "the stage must be empty"); }

        Path scratch = Files.createTempDirectory(stage.getParent(), ".native-", PosixFilePermissions.asFileAttribute(Admission.OWN_FOLDER));
        try {
            StageInstalledNative work = new StageInstalledNative(scratch);
            Admission admission = new Admission(signer);
            for (String member : members) work.admit(admission, reader, bundle, member);
            admission.finish(packageName);
            Set<String> androids = work.checkDependencies(wanted, !dynamic.isEmpty());
            work.moveTo(stage);
            return androids;
        } finally {
            deleteAll(files(scratch));
            Files.delete(scratch);
        }
    }

    private static boolean isPrivate(Path folder) throws IOException {
        return Files.isDirectory(folder, LinkOption.NOFOLLOW_LINKS) && Files.getPosixFilePermissions(folder).equals(Admission.OWN_FOLDER);
    }
    private static List<Path> files(Path folder) throws IOException {
        try (var files = Files.list(folder)) { return files.toList(); }
    }
    private static void deleteAll(Collection<Path> files) throws IOException {
        for (Path file : files) Files.deleteIfExists(file);
    }
    private Path temporary() throws IOException {
        return Files.createTempFile(scratch, null, null, PosixFilePermissions.asFileAttribute(Admission.OWN_FILE));
    }

    private void admit(Admission admission, Path reader, Path bundle, String member) throws IOException {
        // Java can only read a ZIP file on the disk, so this copies what the signature was checked of.
        Path copy = temporary();
        try (ApkReader apk = new ApkReader(reader, bundle, member)) {
            if (admission.admit(apk, copy)) return;
            int before = libraries.size();
            extract(copy);
            require(admission.last().abis().contains(InstallIdentity.ABI) == libraries.size() > before,
                    "the APK's architectures are not those of its libraries");
        } finally {
            Files.delete(copy);
        }
    }

    private void extract(Path apk) throws IOException {
        try (ZipFile zip = new ZipFile(apk.toFile())) {
            require(zip.size() <= MAX_FILES, "too many files in the APK");
            long expanded = 0;
            Set<String> names = new HashSet<>();
            for (var entries = zip.entries(); entries.hasMoreElements();) {
                ZipEntry entry = entries.nextElement();
                require(names.add(entry.getName()) && entry.getSize() >= 0 && entry.getSize() <= MAX_EXPANDED_BYTES - expanded,
                        "repeated or too large files in the APK");
                expanded += entry.getSize();
                if (entry.getName().startsWith("lib/") && !entry.isDirectory()) extract(zip, entry);
            }
        }
    }

    private void extract(ZipFile zip, ZipEntry entry) throws IOException {
        // An APK for all phones has the same libraries for other processors too.
        if (InstallIdentity.ABIS.stream().anyMatch(abi -> !abi.equals(InstallIdentity.ABI) && entry.getName().startsWith("lib/" + abi + "/"))) return;
        require(entry.getName().startsWith(FOLDER), "library of an unknown architecture");
        String name = entry.getName().substring(FOLDER.length());
        require(ElfLibrary.isFileName(name) && !isAndroids(name) && !name.equals(ENTRY_ALIAS), "invalid library name " + name);
        require(!libraries.containsKey(name) && libraries.size() < MAX_LIBRARIES && entry.getSize() <= ElfLibrary.MAX_SIZE
                && entry.getSize() <= MAX_LIBRARY_BYTES - libraryBytes, "repeated, too many or too large libraries");
        Path file = temporary();
        try (InputStream in = zip.getInputStream(entry); OutputStream out = Files.newOutputStream(file, StandardOpenOption.WRITE)) {
            CRC32 sum = new CRC32();
            byte[] buffer = new byte[128 * 1024];
            long size = 0;
            for (int count; (count = in.read(buffer)) != -1; size += count) {
                require(count <= entry.getSize() - size, "library larger than the APK says");
                out.write(buffer, 0, count);
                sum.update(buffer, 0, count);
            }
            require(size == entry.getSize() && sum.getValue() == entry.getCrc(), "damaged library " + name);
        }
        Files.setPosixFilePermissions(file, Admission.READ_ONLY);
        ElfLibrary elf = ElfLibrary.read(file);
        require(elf.name() == null || elf.name().equals(name), "library with another name " + name);
        libraryBytes += entry.getSize();
        libraries.put(name, new Library(file, entry.getSize(), elf));
    }

    /** What is wanted, and all that it needs, must be there. An app may have others, which it can open later. */
    private Set<String> checkDependencies(Set<String> wanted, boolean sameFolder) throws IOException {
        Set<String> androids = new TreeSet<>();
        Set<String> done = new HashSet<>();
        for (String name : wanted) {
            require(libraries.containsKey(name), "the app has no library " + name);
            follow(name, new HashSet<>(), done, androids, sameFolder);
        }
        return androids;
    }

    private void follow(String name, Set<String> above, Set<String> done, Set<String> androids, boolean sameFolder) throws IOException {
        if (done.contains(name)) return;
        require(above.add(name), "libraries that need each other");
        ElfLibrary elf = libraries.get(name).elf;
        for (String needed : elf.needed()) {
            if (SYSTEM.contains(needed)) continue;
            if (SUPPORTED.contains(needed)) {
                androids.add(needed);
                continue;
            }
            require(libraries.containsKey(needed), "unsupported or missing library " + needed + ", which " + name + " needs");
            require(sameFolder || elf.besideItself(), name + " does not say where " + needed + " is");
            follow(needed, above, done, androids, sameFolder);
        }
        above.remove(name);
        done.add(name);
    }

    /** All or none. */
    private void moveTo(Path stage) throws IOException {
        List<Path> moved = new ArrayList<>();
        try {
            for (var library : libraries.entrySet()) {
                Path to = stage.resolve(library.getKey());
                Files.move(library.getValue().file, to);
                moved.add(to);
            }
        } catch (IOException failure) {
            deleteAll(moved);
            throw failure;
        }
    }
}
