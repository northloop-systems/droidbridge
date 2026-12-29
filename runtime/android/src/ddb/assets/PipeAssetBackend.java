package ddb.assets;

import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** Takes the pipes to the asset service, which the launcher left open as numbers 3 and 4. */
public final class PipeAssetBackend {
    private static final int REQUESTS = 3;
    private static final int REPLIES = 4;
    private static final int TYPE_OF_FILE = 0170000;
    private static final int PIPE = 0010000;

    private static boolean issued;

    private PipeAssetBackend() { }

    public static synchronized AssetBackend connectInherited() throws IOException {
        if (issued) throw new IOException("one inherited asset client per JVM");
        issued = true;
        Path tx = pipe(REQUESTS), rx = pipe(REPLIES);
        if (Files.readSymbolicLink(tx).equals(Files.readSymbolicLink(rx)))
            throw new IOException("inherited asset directions alias the same pipe");
        InputStream input = new FileInputStream(rx.toFile());
        try {
            OutputStream output = Files.newOutputStream(tx, StandardOpenOption.WRITE);
            Closeable close = () -> {
                try { output.close(); } finally { input.close(); }
            };
            try {
                return new AssetWireBackend(input, output, close);
            } catch (IOException | RuntimeException failure) {
                try { close.close(); } catch (IOException suppressed) { failure.addSuppressed(suppressed); }
                throw failure;
            }
        } catch (IOException | RuntimeException failure) {
            try { input.close(); } catch (IOException suppressed) { failure.addSuppressed(suppressed); }
            throw failure;
        }
    }

    private static Path pipe(int descriptor) throws IOException {
        Path self = Path.of("/proc/self/fd/" + descriptor);
        String target = Files.readSymbolicLink(self).toString();
        if (!target.matches("pipe:\\[[0-9]+\\]")
                || ((Integer) Files.getAttribute(self, "unix:mode") & TYPE_OF_FILE) != PIPE)
            throw new IOException("inherited asset endpoint is not an anonymous pipe");
        return self;
    }
}
