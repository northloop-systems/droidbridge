package dev.ddb.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import java.io.InputStream;
import java.io.IOException;

public final class SurfaceActivity extends Activity implements SurfaceHolder.Callback {
    private SurfaceView view;
    private Surface live, retired;
    private int creates, changes, destroys;
    private String mode;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("ordinary Application native load missing");
        mode = getApplicationInfo().metaData.getString("surface-mode");
        int value = 0;
        try (InputStream input = getAssets().open("color.bin")) {
            for (int i = 0; i < 3; i++) {
                int channel = input.read();
                if (channel < 0) throw new AssertionError("asset color truncated");
                value = (value << 8) | channel;
            }
            if (input.read() != -1) throw new AssertionError("asset color trailing data");
        } catch (IOException failure) { throw new IllegalStateException("split asset not available", failure); }
        SurfaceRenderer.setColor(value);
        view = new SurfaceView(this) {
            // Deliberately different from actual native pixels: launcher must
            // never substitute this software Canvas as the native frame.
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xffaa0000); }
        };
        SurfaceHolder holder = view.getHolder();
        holder.addCallback(this);
        if (holder.getSurface().isValid()) throw new AssertionError("unattached holder already valid");
        holder.setFixedSize(40, 30);
        setContentView(view);
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        live = holder.getSurface();
        if (++creates != 1 || !holder.isCreating() || !live.isValid())
            throw new AssertionError("actual managed Surface creation");
    }
    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        if (++changes != 1 || holder.getSurface() != live || !live.isValid()
                || width != 40 || height != 30 || format != 1
                || holder.getSurfaceFrame().width() != width || holder.getSurfaceFrame().height() != height)
            throw new AssertionError("Surface geometry mismatch");
        if ("null".equals(mode)) {
            SurfaceRenderer.present(null);
            throw new AssertionError("null Surface accepted");
        }
        if ("foreign".equals(mode)) {
            Surface other = new SurfaceView(this).getHolder().getSurface();
            if (other.isValid()) throw new AssertionError("unattached Surface unexpectedly valid");
            SurfaceRenderer.present(other);
            throw new AssertionError("unattached Surface accepted");
        }
        if (SurfaceRenderer.present(live) != (width << 16 | height))
            throw new AssertionError("actual ARM64 ANativeWindow dimensions or presentation failed");
        if (SurfaceRenderer.staleWindowWidth() != -22)
            throw new AssertionError("native-window pointer retained past scoped call");
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        if (++destroys != 1 || holder.getSurface() != live || !live.isValid())
            throw new AssertionError("Surface destruction order");
        retired = live;
    }
    @Override protected void onDestroy() {
        super.onDestroy();
        if (creates != 1 || changes != 1 || destroys != 1 || retired != live || retired.isValid())
            throw new AssertionError("retired Surface generation remains valid");
        if ("stale".equals(mode)) {
            SurfaceRenderer.present(retired);
            throw new AssertionError("retired Surface accepted");
        }
        if (SurfaceRenderer.staleWindowWidth() != -22)
            throw new AssertionError("native window survived Surface destruction");
        System.err.println("DDB authored Surface lifecycle: create, actual present, native scope retired, managed destroy");
    }
}
