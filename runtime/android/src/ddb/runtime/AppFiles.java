package ddb.runtime;

import android.content.res.Resources;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Path;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** The files in the app's APK, which is only opened when the first one is wanted. */
final class AppFiles implements Resources.PackedFiles {
    private static final int LARGEST = 64 << 20;
    private final Path apk;
    private ZipFile open;

    AppFiles(Path apk) { this.apk = apk; }

    @Override public synchronized byte[] read(String path) throws IOException {
        if (open == null) open = new ZipFile(apk.toFile());
        ZipEntry entry = open.getEntry(path);
        if (entry == null) throw new FileNotFoundException("not in the APK");
        try (InputStream in = open.getInputStream(entry)) {
            byte[] data = in.readNBytes(LARGEST + 1);
            if (data.length > LARGEST) throw new IOException("too large");
            return data;
        }
    }
}
