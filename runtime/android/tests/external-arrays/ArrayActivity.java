package dev.ddb.external;

import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;
import java.util.Arrays;

public final class ArrayActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("normal native library load did not happen");
        byte[] bytes = {Byte.MIN_VALUE, 0, Byte.MAX_VALUE};
        int[] ints = {Integer.MIN_VALUE, 0, Integer.MAX_VALUE};
        ArrayBridge.mutateBytes(bytes);
        ArrayBridge.mutateInts(ints);
        if (!Arrays.equals(bytes, new byte[]{Byte.MAX_VALUE, -1, Byte.MIN_VALUE})
                || !Arrays.equals(ints, new int[]{Integer.MAX_VALUE, -1, Integer.MIN_VALUE}))
            throw new AssertionError("actual JVM array writeback");
        ArrayBridge.mutateBytes(null);
        ArrayBridge.mutateInts(null);
        byte[] createdBytes = ArrayBridge.newBytes();
        int[] createdInts = ArrayBridge.newInts();
        if (!Arrays.equals(createdBytes, new byte[]{-7, 0, 127, -128})
                || !Arrays.equals(createdInts, new int[]{-7, 0, Integer.MAX_VALUE, Integer.MIN_VALUE}))
            throw new AssertionError("actual JVM new array return");
        if (createdBytes == bytes || createdInts == ints)
            throw new AssertionError("new array aliased input");
        if (ArrayBridge.aliasBytes(bytes) != bytes || ArrayBridge.aliasInts(ints) != ints
                || bytes[1] != 42 || ints[1] != 424242)
            throw new AssertionError("same actual input array return plus writeback");
        if (ArrayBridge.aliasBytes(null) != null || ArrayBridge.aliasInts(null) != null)
            throw new AssertionError("actual null array return");
        if (ArrayBridge.state() != 0x3ff) throw new AssertionError("native array witness coverage");

        String mode = getApplicationInfo().metaData.getString("array-mode");
        if ("too-many-bytes".equals(mode)) {
            ArrayBridge.mutateBytes(new byte[4097]);
            throw new AssertionError("oversized byte array accepted");
        }
        if ("too-many-ints".equals(mode)) {
            ArrayBridge.mutateInts(new int[1025]);
            throw new AssertionError("oversized int array accepted");
        }
        if ("region".equals(mode)) {
            ArrayBridge.mutateBytes(new byte[]{99});
            throw new AssertionError("out-of-range region accepted");
        }
        if ("wrong-return".equals(mode)) {
            ArrayBridge.aliasBytes(new byte[]{66});
            throw new AssertionError("wrong JNI array return accepted");
        }

        final int rgb;
        try (InputStream in = getAssets().open("color.bin")) {
            long value = 0;
            for (int i = 0; i < 3; i++) {
                int next = in.read();
                if (next < 0) throw new AssertionError("split asset truncated");
                value = value << 8 | next;
            }
            if (in.read() != -1) throw new AssertionError("split asset trailing data");
            long result = ArrayBridge.color(0x1234567800000000L | value);
            if (result != (0x1234567800000000L | (value ^ 0x010203)))
                throw new AssertionError("native verified array witness affected frame");
            rgb = (int) result & 0xffffff;
        } catch (IOException failure) { throw new IllegalStateException("split-only asset required", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
