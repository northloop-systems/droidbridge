package ddb.runtime;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardOpenOption;

/** The way to the program that plays sound (src/launcher/audio.rs), which takes it as fast as it plays. */
public final class Sound {
    /** Blocks up to this size arrive in one piece, whoever else sends some. */
    private static final int WHOLE = 4096;
    private static final int HEADER = 12;
    /** Samples in a block. */
    public static final int LONGEST = (WHOLE - HEADER) / Short.BYTES;

    private static Path place = Paths.get("/ddb-live/audio");
    private static OutputStream pipe;

    private Sound() { }

    /** For the tests. */
    static synchronized void use(Path other) {
        place = other;
        pipe = null;
    }

    public static synchronized boolean ready() {
        if (pipe != null) return true;
        try {
            // Without anything that would create it, as it may be gone.
            pipe = Files.newOutputStream(place, StandardOpenOption.WRITE);
            return true;
        } catch (IOException missing) {
            System.err.println("DDB there is no sound: " + missing);
            return false;
        }
    }
    private static synchronized OutputStream pipe() { return pipe; }

    /** Returns false if it was not played. */
    public static boolean play(int rate, int channels, short[] samples) {
        ByteBuffer block = ByteBuffer.allocate(HEADER + samples.length * Short.BYTES).order(ByteOrder.LITTLE_ENDIAN);
        block.putInt(rate).putInt(channels).putInt(samples.length * Short.BYTES);
        for (short sample : samples) block.putShort(sample);
        try {
            pipe().write(block.array());
            return true;
        } catch (IOException gone) {
            return false;
        }
    }
}
