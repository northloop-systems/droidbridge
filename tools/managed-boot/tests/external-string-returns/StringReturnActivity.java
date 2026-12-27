package dev.ddb.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class StringReturnActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("normal loadLibrary absent");
        String expected = "A\u0000\uD83D\uDE03Z";
        String utf16 = StringBridge.createUtf16();
        if (!StringBridge.matchesExpected(utf16) || StringBridge.matchesExpected(null)
                || StringBridge.matchesExpected("different"))
            throw new AssertionError("JNI String to boolean");
        String mutf8 = StringBridge.createModifiedUtf8();
        if (!expected.equals(utf16) || !expected.equals(mutf8) || utf16 == mutf8 || utf16 == expected)
            throw new AssertionError("real JVM new String content and identity");
        String alias = StringBridge.transfer(expected);
        if (alias != expected) throw new AssertionError("actual input String alias not preserved");
        if (StringBridge.transfer(null) != null) throw new AssertionError("actual null String return");
        String fresh = StringBridge.transfer("new");
        if (!expected.equals(fresh) || fresh == expected)
            throw new AssertionError("new String return from String argument");
        if (StringBridge.state() != 31) throw new AssertionError("native String witness");
        String mode = getApplicationInfo().metaData.getString("string-mode");
        if ("invalid".equals(mode)) {
            StringBridge.transfer("invalid");
            throw new AssertionError("invalid UTF8 accepted");
        }
        if ("wrong".equals(mode)) {
            StringBridge.transfer("wrong");
            throw new AssertionError("wrong reference accepted");
        }
        if ("stale".equals(mode)) {
            StringBridge.transfer("stale");
            throw new AssertionError("stale reference accepted");
        }
        final int rgb;
        try (InputStream input = getAssets().open("color.bin")) {
            long source = 0;
            for (int i = 0; i < 3; i++) {
                int next = input.read();
                if (next < 0) throw new AssertionError("signed asset truncated");
                source = source << 8 | next;
            }
            if (input.read() != -1) throw new AssertionError("signed asset length");
            long result = StringBridge.color(0x1234567800000000L | source);
            if (result != (0x1234567800000000L | (source ^ 0x010203)))
                throw new AssertionError("actual JNI String witness affected frame");
            rgb = (int) result & 0xffffff;
        } catch (IOException failure) { throw new IllegalStateException("split asset unavailable", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
