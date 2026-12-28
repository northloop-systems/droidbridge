package org.northloop.ddb.fixture;

import android.app.Activity;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Bundle;
import android.view.View;
import java.io.IOException;
import java.io.InputStream;

public final class BootActivity extends Activity {
    private static native int nativeBridgeRead();
    private static native int nativeBridgeTransform(int value);
    private static native void nativeBridgeReset();
    private static native int nativeBridge(int value, String witness);

    private static void verifyTypedNativeMethods() {
        if (nativeBridgeRead() != 11) throw new IllegalStateException("initial native scalar");
        int input = Integer.MIN_VALUE + 41;
        int expected = Integer.rotateLeft(input, 5) ^ 0x51;
        if (nativeBridgeTransform(input) != expected || nativeBridgeRead() != expected) {
            throw new IllegalStateException("typed native integer result");
        }
        nativeBridgeReset();
        if (nativeBridgeRead() != -17) throw new IllegalStateException("typed native void side effect");
        System.err.println("DDB typed native Java assertions: integer argument, result, state, and void side effect passed");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        StartupWitness.activityOnCreate(this, state);
        verifyTypedNativeMethods();
        if (nativeBridge(17, "A\uD83D\uDE03Z") != 42) throw new IllegalStateException("fixture native callback failed");
        final Paint paint = new Paint();
        paint.setColor(0xff000000 | palette());
        setContentView(new View(this) {
            @Override
            protected void onDraw(Canvas canvas) {
                canvas.drawColor(0xff112233);
                canvas.drawRect(6, 5, 20, 17, paint);
            }
        });
    }

    private int palette() {
        try (InputStream input = getAssets().open("fixture/palette.rgb")) {
            int rgb = 0;
            for (int n = 0; n < 6; n++) {
                int digit = Character.digit(input.read(), 16);
                if (digit < 0) throw new IOException("short or invalid fixture palette");
                rgb = (rgb << 4) | digit;
            }
            if (input.read() != -1) throw new IOException("unexpected trailing palette data");
            return rgb;
        } catch (IOException error) {
            throw new IllegalStateException("fixture asset did not load", error);
        }
    }
}
