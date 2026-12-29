import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;

/**
 * READER BUNDLE PACKAGE SIGNER APK...: gives the running app its assets, after checking its APKs.
 * The Java side asks on pipe 3 and is answered on pipe 4, the ARM64 side on 5 and 6. It says when
 * it is ready, and ends when its input does.
 */
public final class SignedAssetService implements AutoCloseable {
    static final String READY = "DDB signed asset service ready";
    private static final int FIRST_PIPE = 3;
    private static final int PIPES = 4;
    private static final int TYPE_OF_FILE = 0170000;
    private static final int PIPE = 0010000;

    private final List<ApkReader> readers = new ArrayList<>();
    private final AssetCatalog catalog = new AssetCatalog();
    private final ExecutorService workers = Executors.newVirtualThreadPerTaskExecutor();
    private final List<AutoCloseable> pipes = new ArrayList<>();
    private final List<Future<?>> sessions = new ArrayList<>();
    private boolean closed;

    SignedAssetService(Path reader, Path bundle, String packageName, String signer, List<String> members) throws IOException {
        Admission.checkBundle(bundle, members);
        Admission admission = new Admission(signer);
        try {
            for (String member : members) {
                ApkReader apk = new ApkReader(reader, bundle, member);
                readers.add(apk);
                admission.admit(apk, null);
            }
            admission.finish(packageName);
            for (ApkReader apk : readers) catalog.add(apk);
        } catch (IOException | RuntimeException failure) {
            try {
                close();
            } catch (IOException another) {
                failure.addSuppressed(another);
            }
            throw failure;
        }
    }

    void session(InputStream in, OutputStream out) throws IOException {
        new AssetSession(catalog, new DataInputStream(new BufferedInputStream(in)), new DataOutputStream(new BufferedOutputStream(out))).run();
    }

    private void servePipes() throws IOException {
        List<Path> ends = new ArrayList<>();
        Set<Path> different = new HashSet<>();
        for (int i = 0; i < PIPES; i++) {
            Path end = Path.of("/proc/self/fd/" + (FIRST_PIPE + i));
            if (((Integer) Files.getAttribute(end, "unix:mode") & TYPE_OF_FILE) != PIPE || !different.add(Files.readSymbolicLink(end)))
                throw new IOException("the launcher must give four different pipes");
            ends.add(end);
        }
        for (int i = 0; i < PIPES; i += 2) {
            InputStream in = new FileInputStream(ends.get(i).toFile());
            pipes.add(in);
            OutputStream out = Files.newOutputStream(ends.get(i + 1), StandardOpenOption.WRITE);
            pipes.add(out);
            sessions.add(workers.submit(() -> {
                try (in; out) { session(in, out); }
                return null;
            }));
        }
    }

    @Override public void close() throws IOException {
        if (closed) return;
        closed = true;
        catalog.close();
        List<AutoCloseable> all = new ArrayList<>(pipes);
        // A session that does not end has to, before its reader can be closed in order.
        all.add(() -> {
            workers.shutdown();
            if (workers.awaitTermination(5, TimeUnit.SECONDS)) return;
            readers.forEach(ApkReader::kill);
            workers.shutdownNow();
        });
        all.addAll(readers);
        IOException failure = null;
        for (AutoCloseable part : all) {
            try {
                part.close();
            } catch (Exception error) {
                if (error instanceof InterruptedException) Thread.currentThread().interrupt();
                if (failure == null) failure = new IOException("the asset service did not end well", error);
            }
        }
        if (failure != null) throw failure;
    }

    public static void main(String[] arguments) throws Exception {
        if (arguments.length < 5) throw new IllegalArgumentException("Usage: READER BUNDLE PACKAGE SIGNER APK...");
        List<String> members = List.of(arguments).subList(4, arguments.length);
        try (SignedAssetService service = new SignedAssetService(Path.of(arguments[0]), Path.of(arguments[1]), arguments[2], arguments[3], members)) {
            service.servePipes();
            System.out.println(READY);
            if (System.in.read() != -1) throw new IOException("the asset service takes no input");
            // The app has ended by now, and so has what it was served by.
            for (Future<?> session : service.sessions) session.get(3, TimeUnit.SECONDS);
        }
    }
}
