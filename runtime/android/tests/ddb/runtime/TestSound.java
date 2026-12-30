package ddb.runtime;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Keeps in a file what an app plays. */
public final class TestSound implements AutoCloseable {
    private final Path file = Files.createTempFile("ddb-sound", null);

    public TestSound() throws IOException { Sound.use(file); }

    /** Each block as its rate, channels and samples. */
    public List<String> heard() throws IOException {
        ByteBuffer all = ByteBuffer.wrap(Files.readAllBytes(file)).order(ByteOrder.LITTLE_ENDIAN);
        List<String> blocks = new ArrayList<>();
        while (all.hasRemaining()) {
            String how = all.getInt() + " " + all.getInt() + " ";
            short[] samples = new short[all.getInt() / Short.BYTES];
            for (int i = 0; i < samples.length; i++) samples[i] = all.getShort();
            blocks.add(how + Arrays.toString(samples));
        }
        return blocks;
    }

    @Override public void close() throws IOException { Files.delete(file); Sound.use(file); }
}
