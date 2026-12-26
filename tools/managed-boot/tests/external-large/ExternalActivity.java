package org.northloop.external;
import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.graphics.Canvas;
import java.io.InputStream;
import java.io.IOException;

public final class ExternalActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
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
            setContentView(new View(this) {
                @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | r << 16 | g << 8 | b); }
            });
        } catch (IOException failure) {
            throw new IllegalStateException("required split asset not available", failure);
        }
    }
}
