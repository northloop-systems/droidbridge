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
    private static native void pair(Token first, Other second);
    private static native boolean pair(Token first, Token second);
    private native boolean triple(RefActivity first, Token second, Token third);
    private static native void triple(Token first, Other second, Token third);
    private static native void classAfterDeletion(Token first, Token second);
    private static native boolean badMultiBoolean(Token first, Token second);
    private native boolean label(String label, Token value);
    private static native void decorate(Token first, String label, Token last);
    private static native void suffix(Token first, Token second, String text);
    private static native void retainLabel(Token value, String text);
    private static native void checkRetainedLabel(Token value, String text);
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
        pair(token, new Other());
        if (!pair(token, token) || pair(token, new Token()) || !pair(null, (Token) null)
                || !triple(this, token, token) || triple(new RefActivity(), token, token)
                || triple(this, token, null)) throw new AssertionError("incorrect multi-reference identity");
        triple(token, new Other(), token);
        if (!label("A\u0000\u00e9\ud83d\ude00", token) || !label(null, null))
            throw new AssertionError("incorrect mixed label identity or content");
        decorate(token, "A\u0000\u00e9\ud83d\ude00", token);
        suffix(token, token, "A\u0000\u00e9\ud83d\ude00");
        suffix(token, token, "");
        String mode = getApplicationInfo().metaData.getString("ref-mode");
        if ("subclass".equals(mode)) {
            pair(token, new Subtype());
            throw new AssertionError("subtype unexpectedly crossed exact-class boundary");
        }
        if ("stale".equals(mode)) {
            pair(token, new Other());
            useRetained(token);
            throw new AssertionError("stale token accepted");
        }
        if ("foreign-thread".equals(mode)) {
            Thread other = new Thread(() -> pair(token, token));
            other.start();
            try { other.join(); }
            catch (InterruptedException failure) { throw new AssertionError(failure); }
            throw new AssertionError("foreign thread accepted");
        }
        if ("invalid-boolean".equals(mode)) {
            badBoolean(token);
            throw new AssertionError("noncanonical JNI boolean accepted");
        }
        if ("deleted-class".equals(mode)) {
            classAfterDeletion(token, token);
            throw new AssertionError("deleted class token accepted");
        }
        if ("invalid-multi-boolean".equals(mode)) {
            badMultiBoolean(token, token);
            throw new AssertionError("noncanonical multi-reference boolean accepted");
        }
        if ("borrow-mixed-string".equals(mode)) {
            decorate(token, "leak", token);
            throw new AssertionError("borrowed mixed String accepted");
        }
        if ("deleted-mixed-string".equals(mode)) {
            decorate(token, "gone!!", token);
            throw new AssertionError("deleted mixed String accepted");
        }
        if ("oversized-mixed-string".equals(mode)) {
            label(new String(new char[2049]), token);
            throw new AssertionError("oversized mixed String accepted");
        }
        if ("stale-mixed-string".equals(mode)) {
            retainLabel(token, "remember");
            checkRetainedLabel(token, "remember");
            throw new AssertionError("stale mixed String accepted");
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
