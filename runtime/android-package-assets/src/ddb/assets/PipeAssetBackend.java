package ddb.assets;

import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.FileInputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** Launcher-owned anonymous IPC. No socket path, token file, or package pathname enters the JVM. */
public final class PipeAssetBackend {
    private static boolean issued;

    public static synchronized AssetBackend connectInherited() throws IOException {
        if (issued) throw new IOException("one inherited asset client per JVM");
        issued = true;
        Path tx = pipe(3), rx = pipe(4);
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
                || (((Integer)Files.getAttribute(self, "unix:mode")) & 0170000) != 0010000)
            throw new IOException("inherited asset endpoint is not an anonymous pipe");
        return self;
    }

    private PipeAssetBackend() {}
}
