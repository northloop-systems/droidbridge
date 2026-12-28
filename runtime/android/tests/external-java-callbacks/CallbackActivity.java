package dev.ddb.external;
import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;
import java.io.InputStream;
import java.io.IOException;

public final class CallbackActivity extends Activity {
    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (!NativeApplication.ready) throw new AssertionError("ordinary native load absent");
        CallbackBridge first=new CallbackBridge(0), second=new CallbackBridge(17);
        int source=0;
        try(InputStream stream=getAssets().open("color.bin")) {
            for(int i=0;i<3;i++) {
                int b=stream.read();
                if(b<0)throw new AssertionError("truncated signed asset");
                source=source<<8|b;
            }
            if(stream.read()!=-1)throw new AssertionError("unexpected asset bytes");
        } catch(IOException e){throw new IllegalStateException(e);}
        final int rgb=first.round(source);
        if(rgb!=source+1 || first.readState()!=rgb || second.readState()!=17)
            throw new AssertionError("actual owner callback state and return");
        int extreme=(Integer.MIN_VALUE^17)+1;
        if(second.round(Integer.MIN_VALUE)!=extreme || second.readState()!=extreme || first.readState()!=rgb)
            throw new AssertionError("independent receiver and signed argument");
        int next=(Integer.MAX_VALUE^extreme)+1;
        if(second.round(Integer.MAX_VALUE)!=next || second.readState()!=next)
            throw new AssertionError("signed extreme return");
        String mode=getApplicationInfo().metaData.getString("callback-mode");
        int reject=0;
        switch(mode){
            case "unknown": reject=1; break;
            case "static": reject=2; break;
            case "wrong-descriptor": reject=3; break;
            case "stale-class": reject=4; break;
            case "stale-method": reject=5; break;
            case "exception": reject=6; break;
            case "reenter": reject=7; break;
            case "private": reject=8; break;
            case "inherited": reject=9; break;
            case "wrong-receiver": reject=10; break;
            default: break;
        }
        if(reject!=0){first.refuse(reject);throw new AssertionError("unsupported callback accepted");}
        setContentView(new View(this){
            @Override protected void onDraw(Canvas canvas){canvas.drawColor(0xff000000|rgb);}
        });
    }
}
