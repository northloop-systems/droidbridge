package dev.ddb.external;

import android.app.Activity;
import android.content.res.AssetManager;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class NativeAssetActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("Application native startup missing");
        AssetManager manager = getAssets();
        String mode = getApplicationInfo().metaData.getString("asset-mode");
        if ("null".equals(mode)) {
            NativeAssets.read(null);
            throw new AssertionError("null AssetManager accepted");
        }
        if ("closed".equals(mode)) {
            manager.close();
            NativeAssets.read(manager);
            throw new AssertionError("closed AssetManager accepted");
        }
        final int color = NativeAssets.read(manager);
        if (color < 0 || NativeAssets.stale() != 1)
            throw new AssertionError("native read or scope cleanup failed");
        if (NativeAssets.read(manager) != color || NativeAssets.stale() != 1)
            throw new AssertionError("repeated native capability did not revoke independently");
        try (InputStream input = manager.open("fixture/color.bin")) {
            int javaColor = 0;
            for (int i = 0; i < 3; i++) {
                int n = input.read();
                if (n < 0) throw new AssertionError("short Java asset");
                javaColor = javaColor << 8 | n;
            }
            if (javaColor != color || input.read() != -1)
                throw new AssertionError("Java/native verified asset peers differ");
        } catch (IOException failure) { throw new IllegalStateException("verified Java asset unavailable", failure); }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | color); }
        });
    }
}
