import com.android.apksig.ApkVerifier;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.zip.CRC32;
import java.util.zip.ZipFile;

/** Bounded trusted staging for explicitly admitted, developer-owned ARM64 packages. */
public final class StageInstalledNative {
    private static final int MAX_APK = 16 * 1024 * 1024;
    private static final int MAX_TOTAL_APK = 64 * 1024 * 1024;
    private static final int MAX_MODULE = 2 * 1024 * 1024;
    private static final int MAX_MODULES = 4;
    private static final String PREFIX = "lib/arm64-v8a/";
    private static final String ENTRY_ALIAS = "libddb_admitted_module.so";
    private static final Set<String> PLATFORM = Set.of("libc.so", "libdl.so");

    record Elf(List<String> needed, String soname, boolean origin) {}
    private record Module(String basename, byte[] bytes, Elf elf, int member) {}
    private record Load(long offset, long address, long size) {}

    private static void require(boolean valid, String message) throws IOException {
        if (!valid) throw new IOException(message);
    }

    private static boolean basename(String name) {
        return name.matches("lib[A-Za-z0-9_]{1,96}\\.so");
    }

    private static boolean range(long offset, long size, long limit) {
        return offset >= 0 && size >= 0 && offset <= limit && size <= limit - offset;
    }

    private static String string(ByteBuffer b, int base, int size, long offset) throws IOException {
        require(offset >= 0 && offset < size, "invalid ELF dynamic string offset");
        int at = base + (int) offset;
        int end = at;
        while (end < base + size && end - at <= 128 && b.get(end) != 0) {
            int ch = b.get(end) & 255;
            require(ch >= 32 && ch < 127, "invalid ELF dynamic string encoding");
            end++;
        }
        require(end < base + size && end - at <= 128 && b.get(end) == 0, "invalid ELF dynamic string extent");
        byte[] bytes = new byte[end - at];
        b.duplicate().position(at).get(bytes);
        return new String(bytes, StandardCharsets.US_ASCII);
    }

    // Inspect the bounded ELF program headers, not executable code or symbols.
    // Never resolve host paths or invoke a native loader during this gate.
    static Elf elf(byte[] bytes) throws IOException {
        require(bytes.length >= 64 && bytes.length <= MAX_MODULE, "ELF extent exceeds native admission bound");
        ByteBuffer b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
        require(b.getInt(0) == 0x464c457f && b.get(4) == 2 && b.get(5) == 1 && b.get(6) == 1
                && b.getShort(16) == 3 && (b.getShort(18) & 65535) == 183 && b.getInt(20) == 1
                && (b.getShort(52) & 65535) == 64, "expected ARM64 little-endian ELF shared object");
        long ph = b.getLong(32);
        int entry = b.getShort(54) & 65535;
        int count = b.getShort(56) & 65535;
        require(ph >= 64 && entry == 56 && count > 0 && count <= 64
                && range(ph, (long) entry * count, bytes.length), "invalid ELF program-header extent");
        List<Load> loads = new ArrayList<>();
        long dynOffset = -1, dynAddress = -1, dynSize = 0;
        for (int i = 0; i < count; i++) {
            int p = (int) ph + i * entry;
            int kind = b.getInt(p);
            if (kind == 3) throw new IOException("ELF interpreter is unsupported for an app library");
            long off = b.getLong(p + 8), va = b.getLong(p + 16);
            long size = b.getLong(p + 32), mem = b.getLong(p + 40);
            require(range(off, size, bytes.length) && va >= 0 && mem >= size && va <= Long.MAX_VALUE - mem,
                    "invalid ELF segment extent");
            if (kind == 1) loads.add(new Load(off, va, size));
            if (kind == 2) {
                require(dynOffset < 0 && size >= 16 && size % 16 == 0 && size / 16 <= 4096,
                        "invalid ELF PT_DYNAMIC extent");
                dynOffset = off;
                dynAddress = va;
                dynSize = size;
            }
        }
        require(dynOffset >= 0 && !loads.isEmpty(), "missing ELF dynamic loadable segments");
        int dynamicMappings = 0;
        for (Load load : loads) {
            if (dynAddress >= load.address() && range(dynAddress - load.address(), dynSize, load.size())) {
                require(load.offset() + (dynAddress - load.address()) == dynOffset,
                        "ELF PT_DYNAMIC offset disagrees with its load mapping");
                dynamicMappings++;
            }
        }
        require(dynamicMappings == 1, "ambiguous or absent ELF PT_DYNAMIC load mapping");
        long strings = -1, strSize = -1, soname = -1, runpath = -1;
        List<Long> needed = new ArrayList<>();
        boolean ended = false;
        for (long pos = dynOffset; pos < dynOffset + dynSize; pos += 16) {
            long tag = b.getLong((int) pos), value = b.getLong((int) pos + 8);
            if (tag == 0) { ended = true; break; }
            if (tag == 1) {
                require(needed.size() < 8, "ELF dependency count exceeds bound");
                needed.add(value);
            } else if (tag == 5) {
                require(strings < 0 && value >= 0, "duplicate or invalid ELF DT_STRTAB");
                strings = value;
            } else if (tag == 10) {
                require(strSize < 0 && value > 0 && value <= MAX_MODULE, "duplicate or invalid ELF DT_STRSZ");
                strSize = value;
            } else if (tag == 14) {
                require(soname < 0 && value >= 0, "duplicate or invalid ELF DT_SONAME");
                soname = value;
            } else if (tag == 15 || tag == 29) {
                require(runpath < 0 && value >= 0, "duplicate or invalid ELF search path");
                runpath = value;
            } else if (tag == 0x6ffffefbL || tag == 0x6ffffefcL || tag == 0x7ffffffdL || tag == 0x7fffffffL) {
                throw new IOException("unsupported ELF filter or audit dependency");
            }
        }
        require(ended && strings >= 0 && strSize > 0, "incomplete ELF dynamic string table");
        long stringFile = -1;
        for (Load load : loads) {
            if (strings >= load.address() && range(strings - load.address(), strSize, load.size())) {
                require(stringFile < 0, "ambiguous ELF dynamic string table mapping");
                stringFile = load.offset() + (strings - load.address());
            }
        }
        require(range(stringFile, strSize, bytes.length), "ELF dynamic string table outside file-backed load segments");
        int at = (int) stringFile, size = (int) strSize;
        List<String> deps = new ArrayList<>();
        for (long reference : needed) {
            String dep = string(b, at, size, reference);
            require(basename(dep) && !deps.contains(dep), "invalid ELF dependency basename");
            deps.add(dep);
        }
        String own = soname < 0 ? null : string(b, at, size, soname);
        require(own == null || basename(own), "invalid ELF SONAME");
        boolean origin = runpath >= 0;
        require(!origin || string(b, at, size, runpath).equals("$ORIGIN"), "unsupported ELF runtime search path");
        return new Elf(List.copyOf(deps), own, origin);
    }

    private static void verifySigner(VerifyNestedApk.Bridge view, byte[] expected) throws Exception {
        // Verify the package's real manifest-derived platform range first.
        // A minSdk >= 28 APK can be fully verified using v3 alone by default;
        // additionally require both schemes over the explicit API24+ range.
        var source = new VerifyNestedApk.Slice(view, 0, view.size);
        ApkVerifier.Result signature = new ApkVerifier.Builder(source).build().verify();
        requirePinnedSigner(signature, expected);
        ApkVerifier.Result both = new ApkVerifier.Builder(source).setMinCheckedPlatformVersion(24).build().verify();
        require(both.isVerifiedUsingV2Scheme() && both.isVerifiedUsingV3Scheme(),
                "installed native APK requires verified v2 and v3 signatures");
        requirePinnedSigner(both, expected);
    }

    private static void requirePinnedSigner(ApkVerifier.Result signature, byte[] expected) throws Exception {
        var certs = signature.getSignerCertificates();
        require(signature.isVerified() && certs.size() == 1, "installed native APK requires one verified signer");
        byte[] actual = MessageDigest.getInstance("SHA-256").digest(certs.get(0).getEncoded());
        require(MessageDigest.isEqual(expected, actual), "installed native APK signer does not match expected certificate");
    }

    private static void extract(Path exactApk, int member, Map<String, Module> modules) throws IOException {
        try (ZipFile zip = new ZipFile(exactApk.toFile())) {
            int count = 0;
            long expanded = 0;
            Set<String> seen = new HashSet<>();
            var entries = zip.entries();
            while (entries.hasMoreElements()) {
                var entry = entries.nextElement();
                String name = entry.getName();
                require(++count <= 10000 && seen.add(name) && entry.getSize() >= 0
                        && entry.getSize() <= 128L * 1024 * 1024 - expanded, "installed APK entry bound");
                expanded += entry.getSize();
                if (!name.startsWith("lib/") || entry.isDirectory()) continue;
                require(name.startsWith(PREFIX), "unsupported installed native ABI or path");
                String leaf = name.substring(PREFIX.length());
                require(basename(leaf) && !PLATFORM.contains(leaf) && !modules.containsKey(leaf)
                        && modules.size() < MAX_MODULES && entry.getSize() <= MAX_MODULE,
                        "invalid, shadowing, duplicate or oversized installed native module");
                byte[] bytes;
                try (var in = zip.getInputStream(entry)) {
                    bytes = in.readNBytes(MAX_MODULE + 1);
                }
                CRC32 crc = new CRC32();
                crc.update(bytes);
                require(bytes.length == entry.getSize() && crc.getValue() == entry.getCrc(),
                        "installed native member extent or CRC changed");
                Elf elf = elf(bytes);
                require(elf.soname() == null || elf.soname().equals(leaf), "installed native module SONAME mismatch");
                modules.put(leaf, new Module(leaf, bytes, elf, member));
            }
        }
    }

    private static void graph(String name, Map<String, Module> modules, Set<String> active, Set<String> visited)
            throws IOException {
        if (visited.contains(name)) return;
        require(active.add(name), "cyclic installed native dependency");
        Module module = modules.get(name);
        for (String dep : module.elf().needed()) {
            if (PLATFORM.contains(dep)) continue;
            require(modules.containsKey(dep), "unsupported or missing installed native dependency: " + dep);
            require(module.elf().origin(), "app-owned native dependency requires $ORIGIN runpath");
            graph(dep, modules, active, visited);
        }
        active.remove(name);
        visited.add(name);
    }

    public static void main(String[] args) throws Exception {
        require(args.length >= 7 && args.length <= 14,
                "reader bundle expected-package expected-cert-sha256 entry-basename private-stage exact-members required");
        Path bundle = Path.of(args[1]), out = Path.of(args[5]);
        require(args[3].matches("[0-9a-f]{64}") && basename(args[4]) && !PLATFORM.contains(args[4]),
                "invalid expected signer or installed entry basename");
        byte[] expected = HexFormat.of().parseHex(args[3]);
        var ownerOnly = PosixFilePermissions.fromString("rwx------");
        var readOnly = PosixFilePermissions.fromString("r--------");
        require(Files.isRegularFile(bundle, LinkOption.NOFOLLOW_LINKS)
                && Files.getPosixFilePermissions(bundle).equals(readOnly)
                && Files.getPosixFilePermissions(bundle.toAbsolutePath().getParent()).equals(ownerOnly)
                && Files.isDirectory(out, LinkOption.NOFOLLOW_LINKS)
                && Files.getPosixFilePermissions(out).equals(ownerOnly)
                && Files.getPosixFilePermissions(out.toAbsolutePath().getParent()).equals(ownerOnly),
                "expected private immutable installed bundle and staging directory");
        try (var children = Files.list(out)) {
            require(children.findAny().isEmpty(), "installed native stage is not empty");
        }
        List<InstallIdentity.Member> identities = new ArrayList<>();
        Map<String, Module> modules = new LinkedHashMap<>();
        Set<String> selected = new HashSet<>();
        long total = 0;
        for (int i = 6; i < args.length; i++) {
            require(args[i].matches("[A-Za-z0-9_.-]{1,128}\\.apk") && selected.add(args[i]),
                    "invalid or duplicate selected APK member");
            try (var view = new VerifyNestedApk.Bridge(args[0], args[1], args[i])) {
                require(view.size <= MAX_APK && view.size <= MAX_TOTAL_APK - total,
                        "installed native APK snapshot exceeds staging bound");
                total += view.size;
                verifySigner(view, expected);
                // Copy the exact verified view to a bounded temporary file in
                // the trusted owner-only directory before the irreversible
                // raw-to-identity transition. ZipFile uses the central directory.
                Path temp = Files.createTempFile(out.toAbsolutePath().getParent(), ".native-view-", ".apk",
                        PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
                try {
                    try (var dest = Files.newOutputStream(temp, StandardOpenOption.WRITE)) {
                        byte[] chunk = new byte[128 * 1024];
                        for (long at = 0; at < view.size;) {
                            int n = (int) Math.min(chunk.length, view.size - at);
                            view.read(at, chunk, n);
                            dest.write(chunk, 0, n);
                            at += n;
                        }
                    }
                    Files.setPosixFilePermissions(temp, readOnly);
                    var identity = view.identity();
                    require(i == 6 ? identity.split().isEmpty() : !identity.split().isEmpty()
                            && !identity.feature() && identity.config().isEmpty() && identity.uses().isEmpty(),
                            "unsupported installed native split role");
                    identities.add(identity);
                    int before = modules.size();
                    extract(temp, i - 6, modules);
                    require((modules.size() == before && identity.abis().isEmpty())
                            || (modules.size() > before && identity.abis().equals(Set.of("arm64-v8a"))),
                            "installed native ABI metadata disagrees with selected entries");
                } finally {
                    Files.deleteIfExists(temp);
                }
            }
        }
        InstallIdentity.verify(identities, args[2], "arm64-v8a");
        Module entry = modules.get(args[4]);
        require(entry != null && entry.member() == 0, "selected installed native entry must exist in the base APK");
        require(!modules.containsKey(ENTRY_ALIAS) || args[4].equals(ENTRY_ALIAS), "installed native dependency conflicts with entry alias");
        Set<String> visited = new HashSet<>();
        graph(args[4], modules, new HashSet<>(), visited);
        require(visited.equals(modules.keySet()), "unselected native modules outside admitted dependency graph");
        List<Path> written = new ArrayList<>();
        try {
            for (Module module : modules.values()) {
                Path file = out.resolve(module.basename());
                Files.createFile(file, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
                written.add(file);
                Files.write(file, module.bytes(), StandardOpenOption.WRITE);
                Files.setPosixFilePermissions(file, readOnly);
            }
        } catch (IOException failure) {
            for (Path file : written) {
                try { Files.deleteIfExists(file); } catch (IOException cleanup) { failure.addSuppressed(cleanup); }
            }
            throw failure;
        }
        System.out.println("DDB admitted " + modules.size() + " developer-owned ARM64 module(s) from exact signed package members");
    }
    private StageInstalledNative() {}
}
