import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.zip.ZipInputStream;

/**
 * Trusted stage for the two developer-authored fixture libraries. This is not
 * an arbitrary APK native loader; the exact package, members and module names
 * are supplied by the fixture builder, and only this small profile is admitted.
 */
public final class StageAuthoredNative {
    private static final int MAX_APK = 16 * 1024 * 1024;
    private static final int MAX_MODULE = 2 * 1024 * 1024;
    private static final int MAX_ENTRIES = 4096;
    private static final String PREFIX = "lib/arm64-v8a/";

    private record Module(String basename, byte[] bytes) {}

    private static void require(boolean valid, String message) throws IOException {
        if (!valid) throw new IOException(message);
    }

    private static byte[] raw(VerifyNestedApk.Bridge bridge) throws IOException {
        require(bridge.size <= MAX_APK, "authored member exceeds staging bound");
        byte[] bytes = new byte[(int) bridge.size];
        byte[] chunk = new byte[128 * 1024];
        for (int at = 0; at < bytes.length;) {
            int n = Math.min(chunk.length, bytes.length - at);
            bridge.read(at, chunk, n);
            System.arraycopy(chunk, 0, bytes, at, n);
            at += n;
        }
        return bytes;
    }

    private static Module extract(byte[] apk, String basename) throws IOException {
        require(basename.matches("lib[A-Za-z0-9_]{1,96}\\.so"), "invalid authored module basename");
        byte[] module = null;
        int expanded = 0;
        int count = 0;
        Set<String> seen = new HashSet<>();
        try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(apk))) {
            for (var entry = zip.getNextEntry(); entry != null; entry = zip.getNextEntry()) {
                String name = entry.getName();
                require(++count <= MAX_ENTRIES && seen.add(name), "duplicate or excessive authored entries");
                boolean nativeEntry = name.startsWith("lib/");
                require(!nativeEntry || name.equals(PREFIX + basename), "unexpected authored native entry");
                // Do not allow expanded non-native entries to exceed the
                // small authored profile when advancing the sequential ZIP.
                byte[] bytes = zip.readNBytes((nativeEntry ? MAX_MODULE : MAX_APK) + 1);
                expanded = Math.addExact(expanded, bytes.length);
                require(expanded <= MAX_APK && (!nativeEntry || bytes.length <= MAX_MODULE),
                        "authored ZIP expansion exceeds staging bound");
                if (nativeEntry) {
                    require(!entry.isDirectory() && module == null && bytes.length >= 64,
                            "invalid authored native entry");
                    require(bytes[0] == 0x7f && bytes[1] == 'E' && bytes[2] == 'L' && bytes[3] == 'F'
                            && bytes[4] == 2 && bytes[5] == 1 && bytes[16] == 3 && bytes[17] == 0
                            && bytes[18] == (byte) 183 && bytes[19] == 0,
                            "expected little-endian ARM64 ELF shared object");
                    module = bytes;
                }
            }
        }
        require(module != null, "missing authored native module");
        return new Module(basename, module);
    }

    public static void main(String[] args) throws Exception {
        require(args.length == 5, "reader bundle package entry-basename output-directory required");
        Path bundle = Path.of(args[1]);
        Path out = Path.of(args[4]);
        require(Files.isRegularFile(bundle, LinkOption.NOFOLLOW_LINKS)
                && Files.getPosixFilePermissions(bundle).equals(PosixFilePermissions.fromString("r--------"))
                && Files.getPosixFilePermissions(bundle.toAbsolutePath().getParent())
                        .equals(PosixFilePermissions.fromString("rwx------")),
                "authored bundle must be a private immutable snapshot");
        require(Files.isDirectory(out, LinkOption.NOFOLLOW_LINKS)
                && Files.getPosixFilePermissions(out).equals(PosixFilePermissions.fromString("rwx------")),
                "stage directory must be private");
        String helper = "libddb_fixture_helper.so";
        require(!args[3].equals(helper), "entry conflicts with dependency");
        List<Module> modules = new ArrayList<>();
        try (var base = new VerifyNestedApk.Bridge(args[0], args[1], "base.apk");
             var assets = new VerifyNestedApk.Bridge(args[0], args[1], "config.assets.apk");
             var dep = new VerifyNestedApk.Bridge(args[0], args[1], "config.native.apk")) {
            byte[] signer = VerifyNestedApk.signer(base);
            require(MessageDigest.isEqual(signer, VerifyNestedApk.signer(assets))
                    && MessageDigest.isEqual(signer, VerifyNestedApk.signer(dep)),
                    "authored split signer mismatch");
            // The reader's raw phase ends permanently when identity() runs.
            // Retain only authenticated, bounded authored bytes in trusted
            // memory; do not stage anything until all membership checks pass.
            byte[] baseBytes = raw(base);
            byte[] depBytes = raw(dep);
            var b = base.identity();
            var a = assets.identity();
            var d = dep.identity();
            InstallIdentity.verify(List.of(b, a, d), args[2], "arm64-v8a");
            require(b.split().isEmpty() && a.split().equals("config.assets")
                    && a.abis().isEmpty() && d.split().equals("config.native")
                    && b.abis().equals(Set.of("arm64-v8a")) && d.abis().equals(Set.of("arm64-v8a")),
                    "unexpected authored split role");
            modules.add(extract(baseBytes, args[3]));
            modules.add(extract(depBytes, helper));
        }
        // Never expose a file until all signed members and module bytes passed.
        // The caller owns the private directory and removes it on any failure.
        for (Module module : modules) {
            Path p = out.resolve(module.basename());
            Files.write(p, module.bytes(), StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE);
            Files.setPosixFilePermissions(p, PosixFilePermissions.fromString("r--------"));
        }
        System.out.println("DDB staged 2 authored ARM64 modules from the exact verified split views");
    }
    private StageAuthoredNative() {}
}
