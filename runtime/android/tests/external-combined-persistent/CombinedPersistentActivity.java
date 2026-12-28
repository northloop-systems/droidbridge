package dev.ddb.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.FrameLayout;
import java.io.InputStream;
import java.io.IOException;

public class CombinedPersistentActivity extends Activity implements SurfaceHolder.Callback {
    private FrameLayout root;
    private SurfaceView view;
    private Surface live, first, retired;
    private int creates, changes, destroys, rendered;
    private boolean active;
    private int signedColor;
    private boolean audioStarted;
    private String mode;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (!NativeApplication.ready) throw new AssertionError("Application native startup missing");
        mode=getApplicationInfo().metaData.getString("surface-mode");
        int rgb=0;
        try(InputStream input=getAssets().open("fixture/color.bin")) {
            for(int n=0;n<3;n++){
                int channel=input.read();
                if(channel<0)throw new AssertionError("split color truncated");
                rgb=rgb<<8|channel;
            }
            if(input.read()!=-1)throw new AssertionError("split asset trailing bytes");
        } catch(IOException e){throw new IllegalStateException("signed split asset required",e);}
        signedColor=rgb;
        PersistentRenderer.setColor(rgb);
        root=new FrameLayout(this);
        setContentView(root);
        install(32,24);
    }
    private void install(int width,int height) {
        view=new SurfaceView(this) {
            @Override protected void onDraw(Canvas canvas){canvas.drawColor(0xffaa0000);}
        };
        SurfaceHolder holder=view.getHolder();
        holder.addCallback(this);
        if(holder.getSurface().isValid())throw new AssertionError("unattached holder live");
        holder.setFixedSize(width,height);
        root.addView(view);
    }
    @Override public void surfaceCreated(SurfaceHolder holder) {
        live=holder.getSurface();
        if(!holder.isCreating()||!live.isValid()||live==retired)throw new AssertionError("live replacement creation");
        if(++creates==1)first=live;
        else if(creates!=2||live==first||retired!=first||retired.isValid())throw new AssertionError("replacement reused old Surface");
    }
    @Override public void surfaceChanged(SurfaceHolder holder,int format,int width,int height) {
        int n=++changes;
        int expectW=n==1?32:n==2?40:24, expectH=n==1?24:n==2?30:16;
        if(n>3||holder.getSurface()!=live||!live.isValid()||format!=1||width!=expectW||height!=expectH
                || holder.getSurfaceFrame().width()!=width||holder.getSurfaceFrame().height()!=height)
            throw new AssertionError("real Surface geometry callback");
        if(n==2&&live!=first)throw new AssertionError("resize replaced live Surface generation");
        if(n==1&&"null".equals(mode)){PersistentRenderer.bind(null);throw new AssertionError("null accepted");}
        if(n==1&&"foreign".equals(mode)){PersistentRenderer.bind(new SurfaceView(this).getHolder().getSurface());throw new AssertionError("foreign Surface accepted");}
        if(PersistentRenderer.bind(live)!=(width<<16|height))throw new AssertionError("native persistent bind");
        active=true;
        // Native AssetManager and asynchronous audio execute while the
        // actual retained EGL context is suspended between typed calls.
        checkAssets();
        if (!audioStarted) {
            if (AudioBridge.start(signedColor >> 16) != 0) throw new AssertionError("native asynchronous audio start");
            audioStarted=true;
        }
        if(PersistentRenderer.suspendedWidth()!=-22)throw new AssertionError("retained native window active outside call");
    }
    private void checkAssets() {
        NativeAssets.readVoid(getAssets());
        if(NativeAssets.color()!=signedColor||NativeAssets.stale()!=1)
            throw new AssertionError("real same split asset scope/revocation");
    }
    private int dimensions() {
        return view.getHolder().getSurfaceFrame().width()<<16 | view.getHolder().getSurfaceFrame().height();
    }
    protected void onRendered(int index, int color) {}
    private void render() {
        if(!active || PersistentRenderer.render(live)!=dimensions())throw new AssertionError("persistent actual native render");
        rendered++;
        onRendered(rendered, signedColor);
        if(rendered==1 && "asset-closed".equals(mode)) {
            getAssets().close();
            NativeAssets.readVoid(getAssets());
            throw new AssertionError("retired asset manager accepted");
        }
        if(rendered==1 && "asset-null".equals(mode)) {
            NativeAssets.readVoid(null);
            throw new AssertionError("null asset manager accepted");
        }
        checkAssets();
        if(AudioBridge.progress()<0)throw new AssertionError("asynchronous callback worker failed");
        if(PersistentRenderer.suspendedWidth()!=-22)throw new AssertionError("render leaked active native window authority");
    }
    private void retire() {
        if(!active || PersistentRenderer.retire(live)!=dimensions())throw new AssertionError("persistent native retirement");
        active=false;
        if(PersistentRenderer.suspendedWidth()!=-22)throw new AssertionError("retired native window remained accessible");
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        if(holder.getSurface()!=live||!live.isValid())throw new AssertionError("destruction order");
        destroys++;
        retired=live;
    }
    @Override public boolean onTouchEvent(MotionEvent event) {
        if(event.getActionMasked()==MotionEvent.ACTION_DOWN) {
            // First actual native frame after bind-only Surface callback.
            render();
        } else if(event.getActionMasked()==MotionEvent.ACTION_MOVE) {
            // Same managed Surface, same retained EGL context, distinct call.
            render();
            if(!"resize-live".equals(mode))retire();
            view.getHolder().setFixedSize(40,30);
        } else if(event.getActionMasked()==MotionEvent.ACTION_UP) {
            render();
            if(!"replace-live".equals(mode))retire();
            root.removeView(view);
            if(retired!=first||first.isValid())throw new AssertionError("replacement did not retire first Surface");
            install(24,16);
            if("stale".equals(mode)){
                PersistentRenderer.render(first);
                throw new AssertionError("stale Surface accepted");
            }
        }
        return true;
    }
    @Override protected void onPause() {
        super.onPause();
        if(rendered==3) {
            render();
            if(!"leak".equals(mode))retire();
        }
    }
    @Override protected void onDestroy() {
        super.onDestroy();
        if(creates!=2||changes!=3||destroys!=2||rendered!=4||retired!=live||live.isValid()||first.isValid())
            throw new AssertionError("multi-frame native Surface lifecycle count");
        if(PersistentRenderer.suspendedWidth()!=-22)throw new AssertionError("native window survives destroy");
        if (!audioStarted) throw new AssertionError("native audio not started");
        try {
            boolean done=false;
            for(int i=0;i<1000;i++) {
                int progress=AudioBridge.progress();
                if(progress<0)throw new AssertionError("actual native callback failed");
                if(progress==6){done=true;break;}
                Thread.sleep(2);
            }
            if(!done)throw new AssertionError("native PCM worker timeout");
        } catch(InterruptedException failure){throw new AssertionError(failure);}
        if(!"audio-leak".equals(mode)&&AudioBridge.stop()!=0)throw new AssertionError("native PCM cleanup");
        System.err.println("DDB authored combined persistent Surface, AAsset and asynchronous PCM: explicit scoped retirement");
    }
}
