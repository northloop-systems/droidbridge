import com.android.apksig.ApkVerifier;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.channels.FileChannel;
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
import java.util.TreeSet;
import java.util.zip.CRC32;
import java.util.zip.ZipFile;

/** Bounded trusted staging for explicitly admitted, developer-owned ARM64 packages. */
public final class StageInstalledNative {
    private static final long MAX_APK = 256L * 1024 * 1024;
    private static final long MIN_BUDGET = 128L * 1024 * 1024;
    private static final long MAX_TOTAL_APK = 512L * 1024 * 1024;
    private static final long MAX_ASSET_SPLIT = 1792L * 1024 * 1024;
    private static final long MAX_MODULE = 256L * 1024 * 1024;
    private static final long MAX_MODULE_TOTAL = 512L * 1024 * 1024;
    private static final int MAX_MODULES = 32;
    private static final String PREFIX = "lib/arm64-v8a/";
    private static final String ENTRY_ALIAS = "libddb_admitted_module.so";
    private static final Set<String> PLATFORM = Set.of("libc.so", "libdl.so", "libm.so");
    private static final Set<String> SCALAR_RUNTIME = Set.of("liblog.so", "libandroid.so");
    private static final Set<String> AUDIO_RUNTIME = Set.of("liblog.so", "libandroid.so", "libOpenSLES.so");
    private static final Set<String> COMBINED_RUNTIME = Set.of("liblog.so", "libandroid.so", "libEGL.so", "libGLESv2.so", "libGLESv3.so", "libOpenSLES.so", "libmediandk.so");
    private static final Set<String> SURFACE_RUNTIME = Set.of("liblog.so", "libandroid.so", "libEGL.so", "libGLESv3.so");
    // These names belong to the Android runtime, not app-owned dependency
    // shadow copies. Only an explicit, actually mounted runtime profile may
    // satisfy one; unsupported services remain loader errors.
    private static final Set<String> RESERVED_RUNTIME = Set.of("libc.so", "libdl.so", "libm.so",
            "liblog.so", "libandroid.so", "libEGL.so", "libGLESv1_CM.so", "libGLESv2.so",
            "libGLESv3.so", "libOpenSLES.so", "libOpenMAXAL.so", "libnativewindow.so",
            "libvulkan.so", "libz.so", "libjnigraphics.so", "libaaudio.so", "libmediandk.so",
            "libcamera2ndk.so");

    record Elf(List<String> needed, String soname, boolean origin) {}
    private record Module(String basename, Path file, long size, Elf elf) {}
    private record Load(long offset, long address, long size, long memory) {}

    private static void require(boolean valid, String message) throws IOException {
        if (!valid) throw new IOException(message);
    }

    private static boolean basename(String name) {
        return name.matches("lib[A-Za-z0-9_+.-]{1,96}\\.so") && !name.contains("..");
    }

    private static boolean range(long offset, long size, long limit) {
        return offset >= 0 && size >= 0 && offset <= limit && size <= limit - offset;
    }

    private static ByteBuffer read(FileChannel file, long offset, int size) throws IOException {
        require(range(offset, size, file.size()), "ELF read outside staged module");
        ByteBuffer buffer = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN);
        while (buffer.hasRemaining()) {
            require(file.read(buffer, offset + buffer.position()) > 0, "truncated ELF staged module");
        }
        return buffer.flip();
    }

    private static String string(FileChannel file, long base, long size, long offset) throws IOException {
        require(offset >= 0 && offset < size, "invalid ELF dynamic string offset");
        ByteBuffer b = read(file, base + offset, (int) Math.min(129, size - offset));
        byte[] bytes = new byte[b.remaining()];
        int n = 0;
        while (b.hasRemaining()) {
            int ch = b.get() & 255;
            if (ch == 0) return new String(bytes, 0, n, StandardCharsets.US_ASCII);
            require(ch >= 32 && ch < 127 && n < 128, "invalid ELF dynamic string encoding or extent");
            bytes[n++] = (byte) ch;
        }
        throw new IOException("unterminated ELF dynamic string");
    }

    // Inspect bounded ELF program headers and dynamic strings using positional
    // file reads. The entire module never enters Java heap, and no code runs.
    static Elf elf(Path module) throws IOException {
        try (FileChannel file = FileChannel.open(module, StandardOpenOption.READ)) {
            long length = file.size();
            require(length >= 64 && length <= MAX_MODULE, "ELF extent exceeds native admission bound");
            ByteBuffer h = read(file, 0, 64);
            require(h.getInt(0) == 0x464c457f && h.get(4) == 2 && h.get(5) == 1 && h.get(6) == 1
                    && h.getShort(16) == 3 && (h.getShort(18) & 65535) == 183 && h.getInt(20) == 1
                    && (h.getShort(52) & 65535) == 64, "expected ARM64 little-endian ELF shared object");
            long ph = h.getLong(32);
            int entry = h.getShort(54) & 65535;
            int count = h.getShort(56) & 65535;
            require(ph >= 64 && entry == 56 && count > 0 && count <= 64
                    && range(ph, (long) entry * count, length), "invalid ELF program-header extent");
            ByteBuffer b = read(file, ph, entry * count);
            List<Load> loads = new ArrayList<>();
            long dynOffset = -1, dynAddress = -1, dynSize = 0;
            for (int i = 0; i < count; i++) {
                int p = i * entry;
                int kind = b.getInt(p);
                if (kind == 3) throw new IOException("ELF interpreter is unsupported for an app library");
                long off = b.getLong(p + 8), va = b.getLong(p + 16);
                long size = b.getLong(p + 32), mem = b.getLong(p + 40);
                require(range(off, size, length) && va >= 0 && mem >= size && va <= Long.MAX_VALUE - mem,
                        "invalid ELF segment extent");
                if (kind == 1) {
                    for (Load prior : loads) {
                        require(mem == 0 || prior.memory() == 0 || va + mem <= prior.address()
                                || prior.address() + prior.memory() <= va, "overlapping ELF load ranges");
                    }
                    loads.add(new Load(off, va, size, mem));
                }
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
            ByteBuffer dynamic = read(file, dynOffset, (int) dynSize);
            long strings = -1, strSize = -1, soname = -1, runpath = -1;
            List<Long> needed = new ArrayList<>();
            boolean ended = false;
            while (dynamic.hasRemaining()) {
                long tag = dynamic.getLong(), value = dynamic.getLong();
                if (tag == 0) { ended = true; break; }
                if (tag == 1) {
                    require(needed.size() < 16, "ELF dependency count exceeds bound");
                    needed.add(value);
                } else if (tag == 5) {
                    require(strings < 0 && value >= 0, "duplicate or invalid ELF DT_STRTAB");
                    strings = value;
                } else if (tag == 10) {
                    require(strSize < 0 && value > 0 && value <= length, "duplicate or invalid ELF DT_STRSZ");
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
            require(range(stringFile, strSize, length), "ELF dynamic string table outside file-backed load segments");
            List<String> deps = new ArrayList<>();
            for (long reference : needed) {
                String dep = string(file, stringFile, strSize, reference);
                require(basename(dep) && !deps.contains(dep), "invalid ELF dependency basename");
                deps.add(dep);
            }
            String own = soname < 0 ? null : string(file, stringFile, strSize, soname);
            require(own == null || basename(own), "invalid ELF SONAME");
            boolean origin = runpath >= 0;
            require(!origin || string(file, stringFile, strSize, runpath).equals("$ORIGIN"), "unsupported ELF runtime search path");
            return new Elf(List.copyOf(deps), own, origin);
        }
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

    private static void extract(Path exactApk, Map<String, Module> modules,
                                Path scratch, long budget) throws IOException {
        try (ZipFile zip = new ZipFile(exactApk.toFile())) {
            int count = 0;
            long expanded = 0;
            Set<String> seen = new HashSet<>();
            var entries = zip.entries();
            while (entries.hasMoreElements()) {
                var entry = entries.nextElement();
                String name = entry.getName();
                require(++count <= 10000 && seen.add(name) && entry.getSize() >= 0
                        && entry.getSize() <= 512L * 1024 * 1024 - expanded, "installed APK entry bound");
                expanded += entry.getSize();
                if (!name.startsWith("lib/") || entry.isDirectory()) continue;
                require(name.startsWith(PREFIX), "unsupported installed native ABI or path");
                String leaf = name.substring(PREFIX.length());
                long moduleBytes = modules.values().stream().mapToLong(Module::size).sum();
                require(basename(leaf) && !RESERVED_RUNTIME.contains(leaf) && !modules.containsKey(leaf)
                        && modules.size() < MAX_MODULES && entry.getSize() <= MAX_MODULE
                        && entry.getSize() <= budget - moduleBytes,
                        "invalid, shadowing, duplicate or oversized installed native module");
                Path path = Files.createTempFile(scratch, "module-", ".elf",
                        PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
                boolean retained = false;
                try {
                    CRC32 crc = new CRC32();
                    long written = 0;
                    try (var in = zip.getInputStream(entry); var out = Files.newOutputStream(path, StandardOpenOption.WRITE)) {
                        byte[] chunk = new byte[128 * 1024];
                        for (int n; (n = in.read(chunk)) != -1;) {
                            require(n > 0 && n <= entry.getSize() - written,
                                    "installed native member exceeded declared extent");
                            out.write(chunk, 0, n);
                            crc.update(chunk, 0, n);
                            written += n;
                        }
                    }
                    require(written == entry.getSize() && crc.getValue() == entry.getCrc(),
                            "installed native member extent or CRC changed");
                    Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("r--------"));
                    Elf elf = elf(path);
                    require(elf.soname() == null || elf.soname().equals(leaf), "installed native module SONAME mismatch");
                    modules.put(leaf, new Module(leaf, path, written, elf));
                    retained = true;
                } finally {
                    if (!retained) Files.deleteIfExists(path);
                }
            }
        }
    }

    private static void graph(String name, Map<String, Module> modules, Set<String> active, Set<String> visited,
                              Set<String> runtimeProfile, Set<String> runtimeNeeded, boolean stagedSearch) throws IOException {
        if (visited.contains(name)) return;
        require(active.add(name), "cyclic installed native dependency");
        Module module = modules.get(name);
        for (String dep : module.elf().needed()) {
            if (PLATFORM.contains(dep)) continue;
            if (runtimeProfile.contains(dep)) {
                runtimeNeeded.add(dep);
                continue;
            }
            require(modules.containsKey(dep), "unsupported or missing installed native dependency: " + dep);
            require(stagedSearch || module.elf().origin(), "app-owned native dependency requires $ORIGIN runpath");
            graph(dep, modules, active, visited, runtimeProfile, runtimeNeeded, stagedSearch);
        }
        active.remove(name);
        visited.add(name);
    }

    public static void main(String[] args) throws Exception {
        Set<String> runtimeProfile = Set.of();
        long budget = MAX_MODULE_TOTAL;
        boolean budgetSet = false;
        boolean inflate = false;
        long assetBudget = 0;
        Set<String> dynamic = new TreeSet<>();
        int first = 0;
        while (first < args.length && args[first].startsWith("--")) {
            String option = args[first++];
            if (option.equals("--ndk-scalar-v1") && runtimeProfile.isEmpty()) runtimeProfile = SCALAR_RUNTIME;
            else if (option.equals("--ndk-audio-v1") && runtimeProfile.isEmpty()) runtimeProfile = AUDIO_RUNTIME;
            else if (option.equals("--ndk-surface-v1") && runtimeProfile.isEmpty()) runtimeProfile = SURFACE_RUNTIME;
            else if (option.equals("--ndk-combined-v1") && runtimeProfile.isEmpty()) runtimeProfile = COMBINED_RUNTIME;
            else if (option.equals("--inflate-v1") && !inflate) inflate = true;
            else if (option.startsWith("--dynamic-module=")) {
                String name = option.substring("--dynamic-module=".length());
                require(basename(name) && !RESERVED_RUNTIME.contains(name) && !ENTRY_ALIAS.equals(name)
                        && dynamic.size() < MAX_MODULES - 1 && dynamic.add(name),
                        "invalid, reserved, duplicate or excessive dynamic module");
            }
            else if (option.startsWith("--asset-split-budget=") && assetBudget == 0) {
                String number = option.substring("--asset-split-budget=".length());
                require(number.matches("[1-9][0-9]{0,9}"), "invalid asset-only split byte budget");
                assetBudget = Long.parseLong(number);
                require(assetBudget > MIN_BUDGET && assetBudget <= MAX_ASSET_SPLIT,
                        "asset-only split byte budget outside bounds");
            }
            else if (option.startsWith("--native-budget=") && !budgetSet) {
                String number = option.substring("--native-budget=".length());
                require(number.matches("[1-9][0-9]{0,8}"), "invalid installed native byte budget");
                budget = Long.parseLong(number);
                require(budget <= MAX_MODULE_TOTAL, "installed native byte budget exceeds hard cap");
                budgetSet = true;
            } else throw new IOException("invalid or duplicate installed native staging option");
        }
        if (inflate) {
            require(!runtimeProfile.isEmpty(), "inflate requires a trusted NDK registry");
            runtimeProfile = new HashSet<>(runtimeProfile);
            runtimeProfile.add("libz.so");
        }
        args = java.util.Arrays.copyOfRange(args, first, args.length);
        require(args.length >= 7 && args.length <= 14,
                "[--ndk-scalar-v1|--ndk-surface-v1|--ndk-audio-v1|--ndk-combined-v1] [--native-budget=BYTES] [--asset-split-budget=BYTES] reader bundle expected-package expected-cert-sha256 entry-basename private-stage exact-members required");
        Path bundle = Path.of(args[1]), out = Path.of(args[5]);
        require(args[3].matches("[0-9a-f]{64}") && basename(args[4]) && !RESERVED_RUNTIME.contains(args[4]),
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
        Path scratch = Files.createTempDirectory(out.toAbsolutePath().getParent(), ".native-modules-",
                PosixFilePermissions.asFileAttribute(ownerOnly));
        try {
            List<InstallIdentity.Member> identities = new ArrayList<>();
            Map<String, Module> modules = new LinkedHashMap<>();
            Set<String> selected = new HashSet<>();
            long total = 0, assetRaw = 0, assetExpanded = 0;
            for (int i = 6; i < args.length; i++) {
                require(args[i].matches("[A-Za-z0-9_.-]{1,128}\\.apk") && selected.add(args[i]),
                        "invalid or duplicate selected APK member");
                try (var view = new VerifyNestedApk.Bridge(args[0], args[1], args[i])) {
                    // Large input is eligible only for an explicitly selected
                    // non-base asset role. Code-bearing caps remain unchanged.
                    require(view.size <= MAX_APK || (i != 6 && assetBudget != 0 && view.size <= assetBudget),
                            "installed native APK snapshot exceeds staging bound");
                    verifySigner(view, expected);
                    if (i != 6 && assetBudget != 0) {
                        long expanded = view.assetOnlyExtent();
                        if (expanded > 0) {
                            require(view.size <= assetBudget - assetRaw && expanded <= assetBudget - assetExpanded,
                                    "verified asset-only split aggregate exceeds budget");
                            var identity = view.identity();
                            require(identity.assetRole(),
                                    "unsupported verified asset-only split identity");
                            identities.add(identity);
                            assetRaw += view.size;
                            assetExpanded += expanded;
                            System.out.println("DDB verified asset-only split: raw=" + view.size + " expanded=" + expanded
                                    + " native-staged-bytes=0");
                            continue;
                        }
                    }
                    require(view.size <= MAX_APK && view.size <= MAX_TOTAL_APK - total,
                            "installed native APK snapshot exceeds staging bound");
                    total += view.size;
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
                        extract(temp, modules, scratch, budget);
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
            // Split modules passed the same signer, identity, ABI and ELF checks.
            require(entry != null, "selected installed native entry missing from verified APK set");
            require(!modules.containsKey(ENTRY_ALIAS) || args[4].equals(ENTRY_ALIAS), "installed native dependency conflicts with entry alias");
            Set<String> visited = new HashSet<>();
            Set<String> runtimeNeeded = new TreeSet<>();
            require(!dynamic.contains(args[4]), "entry cannot be selected as a dynamic module");
            for (String name : dynamic)
                require(modules.containsKey(name), "dynamic module missing from verified APK set: " + name);
            graph(args[4], modules, new HashSet<>(), visited, runtimeProfile, runtimeNeeded, !dynamic.isEmpty());
            for (String name : dynamic)
                graph(name, modules, new HashSet<>(), visited, runtimeProfile, runtimeNeeded, true);
            Set<String> unselected = new TreeSet<>(modules.keySet());
            unselected.removeAll(visited);
            require(unselected.isEmpty(), "unselected native modules outside admitted dependency graph of "
                    + args[4] + ": " + unselected);
            List<Path> written = new ArrayList<>();
            try {
                for (Module module : modules.values()) {
                    Path file = out.resolve(module.basename());
                    Files.move(module.file(), file);
                    written.add(file);
                }
            } catch (IOException failure) {
                for (Path file : written) {
                    try { Files.deleteIfExists(file); } catch (IOException cleanup) { failure.addSuppressed(cleanup); }
                }
                throw failure;
            }
            System.out.println("DDB admitted " + modules.size() + " developer-owned ARM64 module(s) from exact signed package members");
            for (String name : runtimeNeeded) System.out.println("DDB runtime dependency: " + name);
            for (String name : dynamic) System.out.println("DDB verified dynamic module: " + name);
        } finally {
            try (var files = Files.list(scratch)) {
                for (Path file : files.toList()) Files.deleteIfExists(file);
            }
            Files.deleteIfExists(scratch);
        }
    }
    private StageInstalledNative() {}
}
