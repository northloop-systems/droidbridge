package dev.ddb.external;
import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.graphics.Canvas;
import java.io.InputStream;
import java.io.IOException;

public final class NativeActivity extends Activity {
    public static native int sample();
    public static native int advance(int value);
    public static native void reset();
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready || sample() != 17) throw new AssertionError("ordinary native init");
        try {
            Class<?> last = Class.forName("org.northloop.external.generated.C30049");
            if (last.getClassLoader() != getClass().getClassLoader())
                throw new AssertionError("generated class loader mismatch");
        } catch (ClassNotFoundException failure) {
            throw new AssertionError("generated class missing from translated archive", failure);
        }
        try (InputStream input = getAssets().open("color.bin")) {
            final int r = input.read(), g = input.read(), b = input.read();
            if (r < 0 || g < 0 || b < 0 || input.read() != -1) throw new AssertionError("asset bytes");
            final int value = (r << 16) | (g << 8) | b;
            final int rgb = advance(value);
            if (rgb != (value ^ 0x010203) || sample() != rgb) throw new AssertionError("actual native result");
            reset();
            if (sample() != 17) throw new AssertionError("actual native reset");
            setContentView(new View(this) {
                @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
            });
        } catch (IOException failure) {
            throw new IllegalStateException("required split asset not available", failure);
        }
    }
}
