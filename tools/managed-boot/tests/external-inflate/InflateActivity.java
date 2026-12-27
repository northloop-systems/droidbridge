package dev.ddb.external;
import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
public final class InflateActivity extends Activity {
    private static native int verify(int input);
    static { System.loadLibrary("external_entry"); }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        int color = verify(0x112233);
        if (color != 0x102030) throw new AssertionError("inflate proof failed: "+color);
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {canvas.drawColor(0xff000000 | color);}
        });
    }
}
