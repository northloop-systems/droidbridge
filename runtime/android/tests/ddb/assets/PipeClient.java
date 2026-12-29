package ddb.assets;

import java.io.IOException;

/** What the app's Java side does with its pipes, as a process of its own. */
public final class PipeClient {
    private PipeClient() { }

    public static void main(String[] arguments) {
        try (AssetBackend backend = PipeAssetBackend.connectInherited()) {
            System.out.println("connected");
            try {
                PipeAssetBackend.connectInherited();
            } catch (IOException second) {
                System.out.println(second.getMessage());
            }
            backend.close();
            System.out.println("ended");
        } catch (IOException failure) {
            System.out.println(failure.getMessage());
        }
    }
}
