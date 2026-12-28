import android.content.res.AssetManager;
import ddb.assets.AssetBackend;
import ddb.assets.PipeAssetBackend;
import java.io.IOException;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HexFormat;

public final class SignedAssetClientTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError("signed asset wire contract");
    }

    public static void main(String[] args) throws Exception {
        try (AssetBackend backend = PipeAssetBackend.connectInherited();
             AssetManager manager = new AssetManager(backend)) {
            check(Arrays.equals(manager.list(""), new String[]{"base.txt", "split"}));
            check(Arrays.equals(manager.list("split"), new String[]{"bulk.bin", "only.txt"}));
            try (var in = manager.open("split/only.txt")) {
                check(Arrays.equals(in.readAllBytes(), new byte[]{76, 68, 68, 66, 33}));
            }
            byte[] buffer = new byte[128 * 1024];
            MessageDigest sha = MessageDigest.getInstance("SHA-256");
            long n = 0;
            try (AssetBackend.AssetFile large = backend.open("split/bulk.bin")) {
                while (n < large.length()) {
                    int got = large.readAt(n, buffer, 0, buffer.length);
                    check(got > 0);
                    sha.update(buffer, 0, got);
                    n += got;
                }
                check(large.readAt(n, buffer, 0, buffer.length) == -1);
            }
            check(n == 40L * 1024 * 1024 && HexFormat.of().formatHex(sha.digest()).equals(args[0]));
            try (var after = backend.open("split/only.txt")) {
                check(after.readAt(0, buffer, 0, 1) == 1 && buffer[0] == 76);
            }
            System.out.printf("Java inherited AssetManager: split-only sentinel and %d-byte SHA verified%n", n);
        }
    }
}
