package dev.ddb.external;
import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import java.io.InputStream;

public final class ArrayActivity extends Activity {
    static { System.loadLibrary("external_entry"); }
    public static class Entry {}
    public static final class Subentry extends Entry {}
    private static native boolean inspect(Entry[] entries);
    private native boolean receiverArray(ArrayActivity[] entries);
    private static native void retain(Entry[] entries);
    private static native void stale(Entry[] entries);
    private static native void bounds(Entry[] entries);
    private static native void deleted(Entry[] entries);
    private static native void exhaust(Entry[] entries);
    private static native void negativeIndex(Entry[] entries);
    private static native void elementHandle(Entry[] entries);
    private static native void nullHandle(Entry[] entries);
    private static native void deletedArray(Entry[] entries);
    private static native int color(int value);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Entry item = new Entry();
        Entry[] entries = {item, null, item, new Entry()};
        if (!inspect(entries) || !inspect(new Entry[0]) || !inspect(null)
                || !inspect(new Entry[16]) || !receiverArray(new ArrayActivity[]{this, new ArrayActivity(), this}))
            throw new AssertionError("incorrect array native witnesses");
        String mode = getApplicationInfo().metaData.getString("array-mode");
        if (!"normal".equals(mode)) System.err.println("DDB authored object array refusal entered: " + mode);
        if ("subclass".equals(mode)) inspect(new Entry[]{new Subentry()});
        else if ("covariant".equals(mode)) inspect(new Subentry[0]);
        else if ("oversized".equals(mode)) inspect(new Entry[17]);
        else if ("bounds".equals(mode)) bounds(entries);
        else if ("negative-index".equals(mode)) negativeIndex(entries);
        else if ("element-handle".equals(mode)) elementHandle(entries);
        else if ("null-handle".equals(mode)) nullHandle(entries);
        else if ("deleted-array".equals(mode)) deletedArray(entries);
        else if ("exhaust".equals(mode)) exhaust(entries);
        else if ("deleted".equals(mode)) deleted(entries);
        else if ("stale".equals(mode)) {retain(entries); stale(entries);}
        else if ("foreign-thread".equals(mode)) {
            Thread thread = new Thread(() -> inspect(entries)); thread.start();
            try { thread.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        }
        if (!"normal".equals(mode)) throw new AssertionError("invalid array unexpectedly accepted");
        final int rgb;
        try (InputStream stream = getAssets().open("fixture/color.bin")) {
            rgb = color((stream.read()<<16)|(stream.read()<<8)|stream.read());
            if (stream.read()!=-1 || rgb!=0x102030) throw new AssertionError("native array oracle");
        } catch (java.io.IOException exc) { throw new AssertionError(exc); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | rgb); }
        });
    }
}
