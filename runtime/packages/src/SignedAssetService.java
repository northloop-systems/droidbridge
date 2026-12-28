import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.FileInputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.NavigableSet;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;

/** Trusted supervisor; no APK bytes over the sandbox-facing IPC. */
public final class SignedAssetService implements AutoCloseable {
    private static final int CHUNK = 128 * 1024;
    private static final int MAX_PATH = 1017;
    private static final int MAX_HANDLES = 4;
    private static final int MAX_CATALOG_NODES = 32768;
    private static final long MAX_CATALOG_BYTES = 16L * 1024 * 1024;
    private static final long MAX_ASSET = 256L * 1024 * 1024;
    private static final long MIN_BUDGET = 128L * 1024 * 1024;
    private static final long MAX_REQUESTS = 1_000_000;
    private static final long MAX_WORK = 32L * 1024 * 1024 * 1024;
    // Mirrors seekable_deflate MAX_GAP; each inner read returns from one bounded page.
    private static final long MAX_INNER_REPLAY_PER_READ = 64L * 1024 * 1024;
    private static final long OUTER_WORK_OVERHEAD = 128L * 1024 * 1024;
    private static final byte[] MAGIC = "DDBAST02".getBytes(StandardCharsets.US_ASCII);

    private record Route(VerifyNestedApk.Bridge bridge, VerifyNestedApk.Bridge.Profile profile, long limit) {}
    private record Opened(Route route, VerifyNestedApk.Asset asset) {}
    private final class Directory {
        final NavigableSet<String> names;
        final String prefix;
        java.util.Iterator<String> cursor;

        Directory(String path, NavigableSet<String> names) {
            this.names = names;
            prefix = path.isEmpty() ? "" : path + "/";
            rewind();
        }

        void rewind() {
            // Native AAssetDir enumerates direct regular files only. The
            // shared immutable catalog retains directory children for Java
            // AssetManager.list; verify native children using its file routes.
            cursor = names.stream().filter(name -> files.containsKey(prefix + name)).iterator();
        }
    }

    // Disjoint from session-local file ids, even across simultaneous pipes.
    // MAX_REQUESTS bounds both counters well below overflow.
    private int nextDirectory = 1 << 30;
    private synchronized int directoryId() { return nextDirectory++; }

    private final List<VerifyNestedApk.Bridge> readers;
    private final Map<String, Route> files = new HashMap<>();
    private final Map<String, NavigableSet<String>> directories = new HashMap<>();
    private final Map<String, Integer> directoryBytes = new HashMap<>();
    private final ExecutorService handlers = Executors.newThreadPerTaskExecutor(Thread.ofVirtual().factory());
    private final List<AutoCloseable> pipes = new ArrayList<>();
    private final Semaphore handles = new Semaphore(MAX_HANDLES);
    private final List<Future<?>> pipeWorkers = new ArrayList<>();
    private volatile boolean closed;
    private long left = MAX_WORK;
    private long requests = MAX_REQUESTS;
    private long catalogBytes;
    private int catalogNodes;

    private SignedAssetService(List<VerifyNestedApk.Bridge> readers) { this.readers = readers; }

    static SignedAssetService admit(String reader, Path bundle, String pkg, String abi, List<String> exactMembers)
            throws Exception {
        return admit(reader, bundle, pkg, abi, exactMembers, 0, null);
    }

    static SignedAssetService admit(String reader, Path bundle, String pkg, String abi, List<String> exactMembers,
                                    long assetBudget, byte[] expectedSigner) throws Exception {
        if (assetBudget != 0 && (assetBudget <= MIN_BUDGET || assetBudget > 1792L * 1024 * 1024
                || expectedSigner == null || expectedSigner.length != 32))
            throw new IOException("invalid explicit asset-only split scope");
        if (exactMembers.isEmpty() || exactMembers.size() > 8 || Set.copyOf(exactMembers).size() != exactMembers.size())
            throw new IOException("select one to eight unique APK members");
        if (!Files.isRegularFile(bundle, LinkOption.NOFOLLOW_LINKS)
                || !Files.getPosixFilePermissions(bundle).equals(PosixFilePermissions.fromString("r--------"))
                || !Files.getPosixFilePermissions(bundle.toAbsolutePath().getParent())
                        .equals(PosixFilePermissions.fromString("rwx------")))
            throw new IOException("APK bundle must be a private immutable snapshot from the trusted installer");
        List<VerifyNestedApk.Bridge> readers = new ArrayList<>();
        SignedAssetService service = new SignedAssetService(readers);
        byte[] certificate = null;
        try {
            List<InstallIdentity.Member> identities = new ArrayList<>();
            long assetRaw = 0, assetExpanded = 0;
            Set<VerifyNestedApk.Bridge> assetOnly = new java.util.HashSet<>();
            for (String member : exactMembers) {
                VerifyNestedApk.Bridge bridge = new VerifyNestedApk.Bridge(reader, bundle.toString(), member);
                readers.add(bridge);
                if (assetBudget != 0 && bridge.size > MAX_ASSET
                        && (readers.size() == 1 || bridge.size > assetBudget))
                    throw new IOException("member raw extent exceeds explicit asset-only split bound");
                byte[] actual = assetBudget == 0 ? VerifyNestedApk.signer(bridge) : VerifyNestedApk.signerBoth(bridge);
                if (expectedSigner != null && !MessageDigest.isEqual(expectedSigner, actual))
                    throw new IOException("asset-only split signer does not match expected certificate");
                long expanded = assetBudget != 0 && readers.size() > 1 ? bridge.assetOnlyExtent() : 0;
                if (assetBudget != 0) {
                    if (expanded > 0) {
                        if (expanded > assetBudget - assetExpanded || bridge.size > assetBudget - assetRaw)
                            throw new IOException("verified asset-only split aggregate exceeds budget");
                        assetRaw += bridge.size;
                        assetExpanded += expanded;
                        assetOnly.add(bridge);
                    } else if (bridge.size > MAX_ASSET)
                        throw new IOException("non-asset APK exceeds unchanged admission bound");
                }
                if (certificate != null && !MessageDigest.isEqual(certificate, actual))
                    throw new IOException("selected APK split signers do not agree");
                certificate = actual;
                var identity = bridge.identity();
                if (expanded > 0 && !identity.assetRole())
                    throw new IOException("unsupported verified asset-only split identity");
                identities.add(identity);
            }
            InstallIdentity.verify(identities, pkg, abi);
            for (VerifyNestedApk.Bridge bridge : readers) {
                int expectedFileCount = bridge.beginAssets();
                service.addCatalog(bridge, expectedFileCount, assetOnly.contains(bridge) ? 2 * MAX_ASSET : MAX_ASSET);
            }
            return service;
        } catch (Exception failure) {
            try { service.close(); } catch (IOException shutdown) { failure.addSuppressed(shutdown); }
            throw failure;
        }
    }

    private void addCatalog(VerifyNestedApk.Bridge bridge, int expectedFiles, long limit) throws IOException {
        ArrayDeque<String> directoriesToVisit = new ArrayDeque<>();
        directoriesToVisit.add("");
        int counted = 0;
        while (!directoriesToVisit.isEmpty()) {
            String directory = directoriesToVisit.removeFirst();
            if (files.containsKey(directory)) throw new IOException("asset path conflicts with package directory");
            String[] children = bridge.list(directory);
            if (children == null) throw new IOException("signed split catalog directory vanished");
            NavigableSet<String> mergedNames = directories.computeIfAbsent(directory, ignore -> new TreeSet<>());
            Set<String> visited = new TreeSet<>();
            int encodedBytes = directoryBytes.getOrDefault(directory, 4);
            for (String child : children) {
                String path = directory.isEmpty() ? child : directory + "/" + child;
                byte[] utf8 = path.getBytes(StandardCharsets.UTF_8);
                catalogBytes += utf8.length;
                if (child.indexOf('/') >= 0 || !visited.add(child) || utf8.length > MAX_PATH
                        || ++catalogNodes > MAX_CATALOG_NODES || catalogBytes > MAX_CATALOG_BYTES) {
                    throw new IOException("signed asset catalog exceeds bounds");
                }
                // Bound the encoded immediate list before serving (one 128 KiB response).
                if (mergedNames.add(child)) {
                    encodedBytes += 2 + child.getBytes(StandardCharsets.UTF_8).length;
                    if (encodedBytes > CHUNK || mergedNames.size() > 16384)
                        throw new IOException("asset listing exceeds wire bound");
                }
                VerifyNestedApk.Bridge.Profile profile = bridge.profile(path);
                if (profile == null) {
                    directoriesToVisit.addLast(path);
                } else {
                    if (directories.containsKey(path) || files.putIfAbsent(path, new Route(bridge, profile, limit)) != null)
                        throw new IOException("conflicting asset path across signed splits");
                    counted++;
                }
            }
            directoryBytes.put(directory, encodedBytes);
        }
        if (counted != expectedFiles) throw new IOException("signed split asset count changed");
    }

    private synchronized void charge(long amount) throws IOException {
        if (closed || requests == 0 || amount < 0 || amount > left)
            throw new IOException("signed asset session budget exhausted");
        requests--;
        left -= amount;
    }

    private static long outerAllowance(Route route, VerifyNestedApk.Bridge.Replay before) throws IOException {
        long upper = route.bridge.checkpoints == 0 ? 0L : route.bridge.size * 5 + OUTER_WORK_OVERHEAD;
        if (before.outer() > upper) throw new IOException("asset reader replay exceeded its bound");
        return upper - before.outer();
    }

    private synchronized void settle(long reserved, long used) throws IOException {
        if (used < 0 || used > reserved) throw new IOException("asset replay exceeded reserved budget");
        left += reserved - used;
    }

    private Opened open(Route route, String path) throws IOException {
        synchronized (route.bridge) {
            VerifyNestedApk.Bridge.Replay before = route.bridge.replay(0);
            long baseline = route.profile.size() + route.profile.compressed();
            long reserved = baseline + outerAllowance(route, before);
            charge(reserved);
            VerifyNestedApk.Asset asset = route.bridge.open(path);
            try {
                if (asset.length != route.profile.size()) throw new IOException("verified asset length changed");
                VerifyNestedApk.Bridge.Replay after = route.bridge.replay(asset.handle);
                if (after.outer() < before.outer() || after.inner() != 0) throw new IOException("bad open replay accounting");
                settle(reserved, baseline + after.outer() - before.outer());
                return new Opened(route, asset);
            } catch (IOException failure) {
                route.bridge.close(asset);
                throw failure;
            }
        }
    }

    private int read(Opened asset, long at, int len, byte[] buffer) throws IOException {
        synchronized (asset.route.bridge) {
            var before = asset.route.bridge.replay(asset.asset.handle);
            long reserved = len + outerAllowance(asset.route, before) + MAX_INNER_REPLAY_PER_READ;
            charge(reserved);
            int count = asset.route.bridge.read(asset.asset, at, buffer, len);
            var after = asset.route.bridge.replay(asset.asset.handle);
            if (after.outer() < before.outer() || after.inner() < before.inner())
                throw new IOException("bad asset read replay accounting");
            settle(reserved, count + after.outer() - before.outer() + after.inner() - before.inner());
            return count;
        }
    }

    // Test-only direct entry; production authority comes from the exact
    // independently inherited descriptors after successful signed admission.
    void session(DataInputStream in, DataOutputStream out) throws IOException {
        session(in, out, false);
    }

    private void session(DataInputStream in, DataOutputStream out, boolean requireEnd) throws IOException {
        Map<Integer, Opened> opened = new HashMap<>();
        Map<Integer, Directory> cursors = new HashMap<>();
        int next = 1;
        try {
            out.write(MAGIC);
            out.flush();
            byte[] buffer = new byte[CHUNK];
            boolean used = false;
            for (int op; (op = in.read()) >= 0;) {
                charge(0);
                used = true;
                switch (op) {
                    case 0 -> {
                        if (!release(opened, cursors)) throw new IOException("failed to revoke signed asset session");
                        out.writeByte(1);
                        out.flush();
                        return;
                    }
                    case 1 -> {
                        String path = readPath(in, false);
                        Route route = files.get(path);
                        if (route == null) out.writeInt(0);
                        else {
                            if (route.profile.size() > route.limit || !handles.tryAcquire())
                                throw new IOException("signed asset session handle or size bound");
                            boolean added = false;
                            try {
                                Opened asset = open(route, path);
                                int id = next++;
                                opened.put(id, asset);
                                added = true;
                                out.writeInt(id);
                                out.writeLong(asset.asset.length);
                            } finally {
                                if (!added) handles.release();
                            }
                        }
                    }
                    case 2 -> {
                        Opened asset = opened.get(in.readInt());
                        long offset = in.readLong();
                        int length = in.readInt();
                        if (asset == null || offset < 0 || offset > asset.asset.length || length < 0 || length > CHUNK)
                            throw new IOException("asset range bounds");
                        if (length == 0 || offset == asset.asset.length) {
                            out.writeInt(0);
                            break;
                        }
                        int count = read(asset, offset, length, buffer);
                        out.writeInt(count);
                        out.write(buffer, 0, count);
                    }
                    case 3 -> {
                        int id = in.readInt();
                        Opened asset = opened.get(id);
                        if (asset == null) throw new IOException("unknown local asset handle");
                        asset.route.bridge.close(asset.asset);
                        opened.remove(id);
                        handles.release();
                        out.writeByte(1);
                    }
                    case 4 -> {
                        NavigableSet<String> children = directories.get(readPath(in, true));
                        if (children == null) out.writeInt(-1);
                        else {
                            out.writeInt(children.size());
                            for (String child : children) {
                                byte[] bytes = child.getBytes(StandardCharsets.UTF_8);
                                out.writeShort(bytes.length);
                                out.write(bytes);
                            }
                        }
                    }
                    case 5 -> {
                        String path = readPath(in, true);
                        var names = directories.get(path);
                        if (names == null) out.writeInt(0);
                        else {
                            int id = directoryId();
                            Directory directory = new Directory(path, names);
                            if (!handles.tryAcquire()) throw new IOException("asset handle bound");
                            cursors.put(id, directory);
                            out.writeInt(id);
                        }
                    }
                    case 6, 7, 8 -> {
                        int id = in.readInt();
                        Directory directory = cursors.get(id);
                        if (directory == null) throw new IOException("unknown local directory handle");
                        if (op == 6) {
                            if (!directory.cursor.hasNext()) out.writeShort(0);
                            else {
                                byte[] name = directory.cursor.next().getBytes(StandardCharsets.UTF_8);
                                out.writeShort(name.length);
                                out.write(name);
                            }
                        } else {
                            if (op == 7) directory.rewind();
                            else {
                                cursors.remove(id);
                                handles.release();
                            }
                            out.writeByte(1);
                        }
                    }
                    default -> throw new IOException("unknown asset opcode");
                }
                out.flush();
            }
            if (requireEnd && used) throw new IOException("used signed asset IPC ended without revocation");
        } finally {
            release(opened, cursors);
        }
    }

    private boolean release(Map<Integer, Opened> opened, Map<Integer, Directory> cursors) {
        handles.release(cursors.size());
        cursors.clear();
        boolean clean = true;
        for (Opened value : opened.values()) {
            try { value.route.bridge.close(value.asset); } catch (IOException failure) { clean = false; }
            handles.release();
        }
        opened.clear();
        return clean;
    }

    private static String readPath(DataInputStream in, boolean allowRoot) throws IOException {
        int n = in.readUnsignedShort();
        if ((!allowRoot && n == 0) || n > MAX_PATH) throw new IOException("bad asset path extent");
        byte[] bytes = in.readNBytes(n);
        if (bytes.length != n) throw new EOFException();
        String result = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
        if (result.isEmpty()) return "";
        if (result.contains("\\") || result.contains(":") || result.codePoints().anyMatch(Character::isISOControl))
            throw new IOException("bad asset path characters");
        String[] pieces = result.split("/", -1);
        if (pieces.length > 32 || Arrays.stream(pieces).anyMatch(p -> p.isEmpty() || p.equals(".") || p.equals("..")))
            throw new IOException("bad relative asset path");
        return result;
    }

    private static Path anonymousPipe(int descriptor) throws IOException {
        Path fd = Path.of("/proc/self/fd/" + descriptor);
        String target = Files.readSymbolicLink(fd).toString();
        if (!target.matches("pipe:\\[[0-9]+\\]")
                || (((Integer)Files.getAttribute(fd, "unix:mode")) & 0170000) != 0010000)
            throw new IOException("asset IPC descriptor is not an inherited anonymous pipe");
        return fd;
    }

    private void pipeSessions() throws IOException {
        Path[] ends = new Path[4];
        Set<Path> distinct = new java.util.HashSet<>();
        for (int i = 0; i < ends.length; i++) {
            ends[i] = anonymousPipe(3 + i);
            if (!distinct.add(Files.readSymbolicLink(ends[i])))
                throw new IOException("asset IPC descriptor aliases another direction");
        }
        for (int i = 0; i < ends.length; i += 2) {
            InputStream receive = new FileInputStream(ends[i].toFile());
            pipes.add(receive);
            OutputStream send = Files.newOutputStream(ends[i + 1], StandardOpenOption.WRITE);
            pipes.add(send);
            pipeWorkers.add(handlers.submit(() -> {
                try (DataInputStream in = new DataInputStream(new BufferedInputStream(receive));
                     DataOutputStream out = new DataOutputStream(new BufferedOutputStream(send))) {
                    session(in, out, true);
                }
                return null;
            }));
        }
    }

    @Override public void close() throws IOException {
        synchronized (this) {
            if (closed) return;
            closed = true;
        }
        IOException failure = null;
        for (AutoCloseable pipe : pipes) {
            try { pipe.close(); } catch (Exception e) {
                if (failure == null) failure = new IOException("failed to close inherited asset pipe", e);
            }
        }
        handlers.shutdown();
        try {
            if (!handlers.awaitTermination(5, TimeUnit.SECONDS)) {
                for (VerifyNestedApk.Bridge reader : readers) reader.reader.destroyForcibly();
                handlers.shutdownNow();
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            for (VerifyNestedApk.Bridge reader : readers) reader.reader.destroyForcibly();
            handlers.shutdownNow();
        }
        for (VerifyNestedApk.Bridge reader : readers) {
            try { reader.close(); } catch (IOException e) { if (failure == null) failure = e; }
        }
        if (failure != null) throw failure;
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 6 || !"--pipes".equals(args[0]))
            throw new IOException("expected inherited asset pipes and selected APK members");
        int first = 1;
        long assetBudget = 0;
        byte[] expectedSigner = null;
        if (args[first].startsWith("--asset-split-budget=")) {
            String value = args[first++].substring("--asset-split-budget=".length());
            if (!value.matches("[1-9][0-9]{0,9}") || args.length < 8
                    || !args[first].matches("--expected-signer=[0-9a-f]{64}"))
                throw new IOException("invalid explicit asset-only split options");
            assetBudget = Long.parseLong(value);
            if (assetBudget <= MIN_BUDGET || assetBudget > 1792L * 1024 * 1024)
                throw new IOException("asset-only split byte budget outside bounds");
            expectedSigner = HexFormat.of().parseHex(args[first++].substring("--expected-signer=".length()));
        }
        try (SignedAssetService service = admit(args[first], Path.of(args[first + 1]), args[first + 2], args[first + 3],
                Arrays.asList(args).subList(first + 4, args.length), assetBudget, expectedSigner)) {
            service.pipeSessions();
            System.out.println("DDB signed asset service ready");
            System.out.flush();
            if (System.in.read() != -1) throw new IOException("invalid inherited asset service supervisor input");
            // The trusted parent lease outlives its children. By EOF they have
            // ended/acked (active peer) or closed untouched (unused peer).
            for (Future<?> worker : service.pipeWorkers) worker.get(3, TimeUnit.SECONDS);
        }
    }
}
