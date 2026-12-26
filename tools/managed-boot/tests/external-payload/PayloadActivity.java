package dev.ddb.external;

import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class PayloadActivity extends Activity {
    static {
        if (!NativeApplication.ready) throw new AssertionError("Application native load incomplete");
        System.loadLibrary("external_entry");
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        NativePayload first = new NativePayload(), second = new NativePayload();
        String value = "A\u0000\uD83D\uDE03Z";
        first.stringValue(value);
        first.stringValue(null);
        first.compound(Integer.MIN_VALUE, value, Long.MAX_VALUE);
        first.compound(Integer.MAX_VALUE, null, Long.MIN_VALUE);
        first.ints(Integer.MIN_VALUE, Integer.MAX_VALUE);
        first.longs(Long.MIN_VALUE, Long.MAX_VALUE);
        first.pairFlag(Long.MIN_VALUE, Long.MAX_VALUE, true);
        second.pairFlag(Long.MAX_VALUE, Long.MIN_VALUE, false);
        first.objectArg(first);
        first.objectArg(second);
        first.objectArg(null);
        String mode = getApplicationInfo().metaData.getString("payload-mode");
        if ("oversize".equals(mode)) {
            first.stringValue(new String(new char[2049]));
            throw new AssertionError("oversized string crossed JNI boundary");
        }
        if ("foreign".equals(mode)) {
            first.objectArg(new Object());
            throw new AssertionError("unadmitted object crossed JNI boundary");
        }
        if (first.read() != 0x7ffL) throw new AssertionError("native string/object/multiargument coverage");
        final int rgb;
        try (InputStream in = getAssets().open("color.bin")) {
            long input = 0;
            for (int i = 0; i < 3; i++) {
                int next = in.read();
                if (next < 0) throw new AssertionError("truncated split asset");
                input = (input << 8) | next;
            }
            if (in.read() != -1) throw new AssertionError("split asset length");
            long result = first.advance(0x1234567800000000L | input);
            if (result != (0x1234567800000000L | (input ^ 0x010203)))
                throw new AssertionError("actual native witness affected frame");
            rgb = (int) result & 0xffffff;
        } catch (IOException failure) { throw new IllegalStateException("required split asset", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
