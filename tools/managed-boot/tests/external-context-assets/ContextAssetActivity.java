package dev.ddb.external;
import android.app.Activity;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.res.AssetManager;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
public final class ContextAssetActivity extends Activity {
    static { System.loadLibrary("external_entry"); }
    private boolean nullManager;
    private boolean retiredTest;
    @Override public AssetManager getAssets(){return nullManager ? null : super.getAssets();}
    private native int read(Context context);
    private native int wrong(Context context);
    private native int stale(Context context);
    @Override protected void onDestroy(){
        super.onDestroy();
        if(retiredTest) new Handler(Looper.getMainLooper()).post(() -> {System.err.println("DDB authored Context negative entry: retired");read(this);throw new AssertionError("retired Context accepted");});
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        int rgb=read(this);
        if (rgb!=0x112233 || read(getApplicationContext())!=rgb || read(getBaseContext())!=rgb)
            throw new AssertionError("real context asset receipt failed");
        String mode=getApplicationInfo().metaData.getString("context-mode");
        retiredTest="retired".equals(mode);
        if ("null".equals(mode)) {System.err.println("DDB authored Context negative entry: null");read(null);throw new AssertionError("null accepted");}
        if ("foreign".equals(mode)) {System.err.println("DDB authored Context negative entry: foreign");read(new ContextWrapper(getBaseContext()));throw new AssertionError("foreign accepted");}
        if ("null-manager".equals(mode)) {System.err.println("DDB authored Context negative entry: null-manager");nullManager=true;read(this);throw new AssertionError("null manager accepted");}
        if ("closed-manager".equals(mode)) {System.err.println("DDB authored Context negative entry: closed-manager");getAssets().close();read(this);throw new AssertionError("closed manager accepted");}
        if ("wrong".equals(mode)) {System.err.println("DDB authored Context negative entry: wrong");wrong(this);throw new AssertionError("wrong accepted");}
        if ("stale".equals(mode)) {System.err.println("DDB authored Context negative entry: stale");stale(this);throw new AssertionError("stale accepted");}
        if ("foreign-thread".equals(mode)) {System.err.println("DDB authored Context negative entry: foreign-thread");
            Thread t=new Thread(() -> read(this));t.start();
            try {t.join();} catch (InterruptedException e){throw new AssertionError(e);}
            throw new AssertionError("foreign thread accepted");
        }
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {canvas.drawColor(0xff000000|rgb);}
        });
    }
}
