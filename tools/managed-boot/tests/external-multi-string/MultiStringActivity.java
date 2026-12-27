package dev.ddb.external;

import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class MultiStringActivity extends Activity {
    static {
        if (!NativeApplication.ready) throw new AssertionError("Application native load incomplete");
        System.loadLibrary("external_entry");
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        MultiStringBridge first = new MultiStringBridge();
        String mode = getApplicationInfo().metaData.getString("multi-string-mode");
        try {
            Class<?> type = MultiStringBridge.class;
            java.lang.reflect.Method read = type.getDeclaredMethod("read");
            Object[] args = {first, null, first, type, read};
            if (MultiStringBridge.invoke(Long.MIN_VALUE, type, read, args) != first
                    || MultiStringBridge.invoke(1, type, read, args) != long.class
                    || !"read".equals(MultiStringBridge.invoke(2, type, read, args))
                    || MultiStringBridge.invoke(3, null, null, null) != null
                    || MultiStringBridge.invoke(4, type, read, args) != args)
                throw new AssertionError("JNI reflection identity or metadata mismatch");
            if ("stale-reflection".equals(mode)) {
                MultiStringBridge.invoke(5, type, read, args);
                throw new AssertionError("stale reflection accepted");
            }
            if ("unknown-getter".equals(mode)) {
                MultiStringBridge.invoke(6, type, read, args);
                throw new AssertionError("unsupported getter accepted");
            }
            if ("oversize-objects".equals(mode)) {
                MultiStringBridge.invoke(4, type, read, new Object[17]);
                throw new AssertionError("oversized Object[] accepted");
            }
        } catch (NoSuchMethodException failure) {
            throw new AssertionError(failure);
        }
        first.fourInt(Integer.MIN_VALUE, -42, 7, Integer.MAX_VALUE);
        MultiStringBridge.fourLong(Long.MAX_VALUE, -4294967297L, 4294967296L, Long.MIN_VALUE);
        String value = "A\u0000\uD83D\uDE03Z", equal = new String(value);
        String different = "B\u0000\uD83D\uDE03Y";
        if (value == equal || !value.equals(equal)) throw new AssertionError("identity fixture");
        first.triple(Long.MIN_VALUE, -73L, Long.MAX_VALUE, value);
        first.triple(Long.MAX_VALUE, 42L, Long.MIN_VALUE, null);
        first.pair(Long.MIN_VALUE, Long.MAX_VALUE, value);
        first.pair(Long.MAX_VALUE, Long.MIN_VALUE, null);
        first.dual(Integer.MIN_VALUE, value, value, Long.MAX_VALUE);
        first.dual(Integer.MAX_VALUE, value, equal, Long.MIN_VALUE);
        first.dual(1, value, different, 9L);
        first.dual(2, null, value, -9L);
        first.dual(3, value, null, 0L);
        first.dual(4, null, null, 7L);
        if ("oversize".equals(mode)) {
            first.dual(5, value, new String(new char[2049]), 0L);
            throw new AssertionError("oversized second String accepted");
        }
        if ("stale".equals(mode)) {
            first.dual(6, value, equal, 0L);
            throw new AssertionError("stale String accepted");
        }
        if ("wrong-pointer".equals(mode)) {
            first.dual(7, value, equal, 0L);
            throw new AssertionError("wrong String pointer accepted");
        }
        if (first.read() != 0xfffL) throw new AssertionError("native four-scalar and dual String coverage");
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
