package dev.ddb.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import java.io.InputStream;
import java.io.IOException;

/** An independent signed developer app exercises three real native services. */
public final class ServiceActivity extends Activity implements SurfaceHolder.Callback {
    private Surface live;
    private String mode;
    private int color, presented;
    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (!NativeApplication.ready) throw new AssertionError("ordinary native load missing");
        mode = getApplicationInfo().metaData.getString("service-mode");
        if ("closed-asset".equals(mode)) getAssets().close();
        NativeAssets.readVoid("null-asset".equals(mode) ? null : getAssets());
        color = NativeAssets.color();
        if (color != 0x112233 || NativeAssets.stale() != 1) throw new AssertionError("native asset scope");
        try (InputStream in = getAssets().open("fixture/color.bin")) {
            if (in.read() != 17 || in.read() != 34 || in.read() != 51 || in.read() != -1)
                throw new AssertionError("Java and native assets disagree");
        } catch (IOException failure) { throw new IllegalStateException(failure); }
        if (AudioBridge.start(color >> 16) != 0) throw new AssertionError("native audio start");
        // PCM runs on its own Bionic pthread during these subsequent JNI calls.
        SurfaceRenderer.setColor(color);
        SurfaceView view = new SurfaceView(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xffaa0000); }
        };
        view.getHolder().setFixedSize(40, 30);
        view.getHolder().addCallback(this);
        setContentView(view);
    }
    @Override public void surfaceCreated(SurfaceHolder holder) { live = holder.getSurface(); }
    @Override public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
        if (holder.getSurface() != live || !live.isValid() || w != 40 || h != 30)
            throw new AssertionError("real scoped geometry");
        if ("null-surface".equals(mode)) { SurfaceRenderer.presentVoid(null); return; }
        if ("foreign-surface".equals(mode)) { SurfaceRenderer.presentInt(Integer.MIN_VALUE, new SurfaceView(this).getHolder().getSurface()); return; }
        SurfaceRenderer.presentVoid(live);
        check(w, h);
        if ("no-present".equals(mode)) { SurfaceRenderer.presentInt(7, live); return; }
        SurfaceRenderer.presentInt(Integer.MIN_VALUE, live);
        check(w, h);
        if (!SurfaceRenderer.presentBool(Integer.MAX_VALUE, live)) throw new AssertionError("true bool result");
        check(w, h);
        if (SurfaceRenderer.presentBool(-1, live)) throw new AssertionError("false bool result");
        check(w, h);
        presented++;
        NativeAssets.readVoid(getAssets());
        if (NativeAssets.color() != color || NativeAssets.stale() != 1)
            throw new AssertionError("native asset capability reuse failed");
    }
    private void check(int w, int h) {
        if (SurfaceRenderer.status() != (w << 16 | h) || SurfaceRenderer.staleWindowWidth() != -22)
            throw new AssertionError("actual scoped presentation and stale window");
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        if (holder.getSurface() != live || !live.isValid()) throw new AssertionError("surface lifecycle");
    }
    @Override protected void onDestroy() {
        super.onDestroy();
        if (presented != 1 || live.isValid()) throw new AssertionError("Surface retirement");
        if ("stale-surface".equals(mode)) { SurfaceRenderer.presentBool(Integer.MAX_VALUE, live); return; }
        try {
            boolean completed = false;
            for (int i=0; i<1000; i++) {
                int progress = AudioBridge.progress();
                if (progress < 0) throw new AssertionError("audio callback failed");
                if (progress == 6) { completed = true; break; }
                Thread.sleep(2);
            }
            if (!completed) throw new AssertionError("PCM callback timeout");
        } catch (InterruptedException failure) { throw new AssertionError(failure); }
        if (!"leak".equals(mode) && AudioBridge.stop() != 0) throw new AssertionError("audio teardown");
        System.err.println("DDB authored typed services: void assets, void/int/bool Surface, asynchronous PCM");
    }
}
