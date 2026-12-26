package dev.ddb.external;
import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class ThreadActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("normal Application did not load native module");
        String mode = getApplicationInfo().metaData.getString("thread-mode");
        if ("leak".equals(mode)) {
            ThreadBridge.roundTrip(1);
            throw new AssertionError("leaked attached pthread accepted");
        }
        if ("wrong".equals(mode)) {
            ThreadBridge.roundTrip(2);
            throw new AssertionError("cross-thread owner JNIEnv accepted");
        }
        if (ThreadBridge.roundTrip(0) != 0 || ThreadBridge.roundTrip(0) != 0)
            throw new AssertionError("actual pthread JVM attach/GetEnv/Detach did not complete");
        final int rgb;
        try (InputStream input = getAssets().open("color.bin")) {
            long source=0;
            for (int i=0;i<3;i++) {
                int next=input.read();
                if(next<0) throw new AssertionError("split asset truncated");
                source=source<<8|next;
            }
            if(input.read()!=-1) throw new AssertionError("asset trailing bytes");
            long result=ThreadBridge.color(0x1234567800000000L|source);
            if(result!=(0x1234567800000000L|(source^0x010203)))
                throw new AssertionError("actual native worker attach witness");
            rgb=(int)result&0xffffff;
        } catch(IOException failure){throw new IllegalStateException("required split asset",failure);}
        setContentView(new View(this){
            @Override protected void onDraw(Canvas canvas){canvas.drawColor(0xff000000|rgb);}
        });
    }
}
