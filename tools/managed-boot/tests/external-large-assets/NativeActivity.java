package dev.ddb.external;
import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class NativeActivity extends Activity {
    private static native int sample();
    private static native int advance(int value);
    private static native void reset();

    private void verifyAsset(String name, int offset, long mib) throws IOException {
        byte[] chunk = new byte[128 * 1024];
        long at = 0;
        try (InputStream input = getAssets().open(name)) {
            for (int count; (count = input.read(chunk)) != -1;) {
                if (count <= 0) throw new AssertionError("asset stream stalled");
                for (int i = 0; i < count; i++)
                    if ((chunk[i] & 255) != (int)((at + i + offset) & 255))
                        throw new AssertionError("signed large asset byte disagrees");
                at += count;
            }
        }
        if (at != mib * 1024 * 1024) throw new AssertionError("signed large asset extent disagrees");
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        final int rgb;
        try {
            verifyAsset("large-a.bin", 17, 135);
            verifyAsset("large-b.bin", 93, 5);
            try (InputStream input = getAssets().open("color.bin")) {
                int color = (input.read() << 16) | (input.read() << 8) | input.read();
                if (input.read() != -1 || color != 0x112233 || sample() != 17)
                    throw new AssertionError("signed split and native initial state");
                rgb = advance(color);
                if (sample() != rgb || rgb != (color ^ 0x010203)) throw new AssertionError("native result");
                reset();
                if (sample() != 17) throw new AssertionError("native reset");
            }
        } catch (IOException error) { throw new IllegalStateException("large signed split unavailable", error); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
        System.err.println("DDB authored large asset: verified all 146800640 streamed bytes and native result");
    }
}
