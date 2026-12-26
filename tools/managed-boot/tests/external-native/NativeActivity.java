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

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        final int rgb;
        try (InputStream in = getAssets().open("color.bin")) {
            int value = 0;
            for (int i = 0; i < 3; i++) {
                int next = in.read();
                if (next < 0) throw new AssertionError("split asset truncated");
                value = (value << 8) | next;
            }
            if (in.read() != -1) throw new AssertionError("unexpected split data");
            if (sample() != 17) throw new AssertionError("initial native state");
            rgb = advance(value);
            if (rgb != (value ^ 0x010203) || sample() != rgb) throw new AssertionError("native return/state");
            reset();
            if (sample() != 17) throw new AssertionError("native void side effect");
        } catch (IOException failure) { throw new IllegalStateException("required split asset not available", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {
                canvas.drawColor(0xff000000 | rgb);
            }
        });
    }
}
