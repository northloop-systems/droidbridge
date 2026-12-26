package dev.ddb.external;
import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class AudioActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("normal Application native load missing");
        String mode = getApplicationInfo().metaData.getString("audio-mode");
        final int seed;
        try (InputStream input = getAssets().open("color.bin")) {
            seed = input.read();
            if (seed < 0) throw new AssertionError("signed split asset seed");
        } catch (IOException error) { throw new IllegalStateException("signed seed unavailable", error); }
        if ("bad-format".equals(mode)) {
            if (AudioBridge.start(-1) != -10) throw new AssertionError("unsupported OpenSL format accepted");
        } else {
            if (AudioBridge.start(seed) != 0) throw new AssertionError("actual OpenSL startup failed");
            boolean complete = false;
            try {
                for (int i = 0; i < 1000; i++) {
                    int progress = AudioBridge.progress();
                    if (progress < 0) throw new AssertionError("native callback failed");
                    if (progress == 6) { complete = true; break; }
                    Thread.sleep(2);
                }
            } catch (InterruptedException failure) { throw new AssertionError(failure); }
            if (!complete) throw new AssertionError("actual asynchronous audio callbacks not completed");
            if (!"leak".equals(mode)) {
                int stop = AudioBridge.stop();
                if (stop != 0) throw new AssertionError("OpenSL queue/player/engine did not terminate: " + stop);
            }
        }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff000000 | seed << 16); }
        });
    }
}
