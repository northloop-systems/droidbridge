package dev.ddb.external;

import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class GeneralActivity extends Activity {
    static {
        if (!NativeApplication.ready || NativeRead.read() != 0x2345678900000017L)
            throw new AssertionError("independent native owner initialized before application registration");
        System.loadLibrary("external_entry");
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        final int rgb;
        try (InputStream in = getAssets().open("color.bin")) {
            long source = 0;
            for (int i = 0; i < 3; i++) {
                int next = in.read();
                if (next < 0) throw new AssertionError("truncated split asset");
                source = (source << 8) | next;
            }
            if (in.read() != -1) throw new AssertionError("asset trailing data");
            NativeState first = new NativeState();
            NativeState second = new NativeState();
            if (first.read() != 0x1234567800000011L || second.read() != first.read())
                throw new AssertionError("native instance receiver read");
            long result = first.advance(0x1234567800000000L | source);
            if (result != (0x1234567800000000L | (source ^ 0x010203))
                    || second.read() != result || NativeRead.read() != 0x2345678900000017L)
                throw new AssertionError("long argument/result or wrong descriptor owner");
            if (!first.toggle(false) || second.toggle(true)) throw new AssertionError("boolean native descriptor");
            second.reset();
            if (first.read() != 0x1234567800000011L) throw new AssertionError("void native method");
            rgb = (int) result & 0xffffff;
        } catch (IOException failure) { throw new IllegalStateException("required split asset not available", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
