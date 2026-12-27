package dev.ddb.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import java.io.IOException;
import java.io.InputStream;

public final class RefActivity extends Activity {
    static { System.loadLibrary("external_entry"); }
    // Neither Token nor Other declares a native method.
    public static class Token { }
    public static final class Other { }
    public static final class Subtype extends Token { }

    private native void accept(Token value);
    private native void accept(Other value);
    private native boolean aliases(RefActivity value);
    private static native boolean present(Token value);
    private static native void retain(Token value);
    private static native void useRetained(Token value);
    private static native boolean badBoolean(Token value);
    private static native int color(int value);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Token token = new Token();
        accept(token);
        accept(new Other());
        accept((Token) null);
        if (!aliases(this) || aliases(new RefActivity()) || aliases(null)
                || !present(token) || present(null)) {
            throw new AssertionError("incorrect typed JNI identity or boolean");
        }
        String mode = getApplicationInfo().metaData.getString("ref-mode");
        if ("subclass".equals(mode)) {
            accept(new Subtype());
            throw new AssertionError("subtype unexpectedly crossed exact-class boundary");
        }
        if ("stale".equals(mode)) {
            retain(token);
            useRetained(token);
            throw new AssertionError("stale token accepted");
        }
        if ("foreign-thread".equals(mode)) {
            Thread other = new Thread(() -> present(token));
            other.start();
            try { other.join(); }
            catch (InterruptedException failure) { throw new AssertionError(failure); }
            throw new AssertionError("foreign thread accepted");
        }
        if ("invalid-boolean".equals(mode)) {
            badBoolean(token);
            throw new AssertionError("noncanonical JNI boolean accepted");
        }
        final int rgb;
        try (InputStream stream = getAssets().open("fixture/color.bin")) {
            int red = stream.read(), green = stream.read(), blue = stream.read();
            if ((red | green | blue) < 0 || stream.read() != -1)
                throw new AssertionError("invalid signed reference fixture asset");
            rgb = color((red << 16) | (green << 8) | blue);
        } catch (IOException failure) { throw new AssertionError(failure); }
        if (rgb != 0x102030) throw new AssertionError("native witness bits not complete");
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
