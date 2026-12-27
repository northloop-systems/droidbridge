package org.northloop.external;

import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.Surface;
import android.view.View;
import android.view.Window;
import android.view.WindowManager.LayoutParams;

@SuppressWarnings("deprecation")
public final class ExternalActivity extends Activity {
    private int changes;
    private String mode;
    private static void require(boolean ok, String message) { if (!ok) throw new AssertionError(message); }
    @Override public void onWindowAttributesChanged(LayoutParams params) {
        require(params == getWindow().getAttributes(), "wrong owned window attributes");
        changes++;
        if ("callback-error".equals(mode)) throw new IllegalStateException("authored window callback failure");
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        mode = getApplicationInfo().metaData.getString("window-mode", "normal");
        Window w = getWindow();
        int expected = "default".equals(mode) ? ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
        require(getRequestedOrientation() == expected, "manifest orientation not propagated");
        try {
            ActivityInfo first=getPackageManager().getActivityInfo(getIntent().getComponent(), 0);
            require(first.screenOrientation == expected, "ActivityInfo manifest orientation");
            first.screenOrientation=99;
            require(getPackageManager().getActivityInfo(getIntent().getComponent(),0).screenOrientation == expected,"metadata snapshot alias");
        } catch (PackageManager.NameNotFoundException e) { throw new AssertionError(e); }
        setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT);
        require(getRequestedOrientation()==ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT,"requested orientation state");
        try { setRequestedOrientation(999); throw new AssertionError("invalid orientation accepted"); }
        catch (IllegalArgumentException expectedFailure) { }
        require(getRequestedOrientation()==ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT,"invalid orientation mutated state");
        require(getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE
            && getWindowManager().getDefaultDisplay().getRotation()==Surface.ROTATION_0,"requested orientation faked physical rotation");
        require(requestWindowFeature(Window.FEATURE_NO_TITLE) && w.hasFeature(Window.FEATURE_NO_TITLE),"no-title request");
        require(!w.requestFeature(Window.FEATURE_ACTION_BAR) && !w.hasFeature(Window.FEATURE_ACTION_BAR),"unsupported feature admitted");
        LayoutParams initial = w.getAttributes();
        LayoutParams external = new LayoutParams();
        external.flags = LayoutParams.FLAG_NOT_TOUCHABLE;
        // Independent value object copy exposes changed masks without applying unsupported geometry.
        LayoutParams scratch = new LayoutParams();
        external.x = 4;
        require(scratch.copyFrom(external)==(LayoutParams.LAYOUT_CHANGED|LayoutParams.FLAGS_CHANGED),"copyFrom change bits");
        require(scratch.x == 4 && scratch.flags == external.flags && scratch.copyFrom(external)==0,"copyFrom fields and stable mask");
        external.x = 0;
        w.setAttributes(external);
        require(w.getAttributes()==initial && initial.flags==LayoutParams.FLAG_NOT_TOUCHABLE,"attribute ownership");
        external.flags=0;
        require(initial.flags==LayoutParams.FLAG_NOT_TOUCHABLE,"external mutable attributes escaped");
        w.clearFlags(LayoutParams.FLAG_NOT_TOUCHABLE);
        require(initial.flags==0 && changes==2,"masked clear and dispatch");
        w.setFlags(LayoutParams.FLAG_NOT_TOUCHABLE | LayoutParams.FLAG_FULLSCREEN, LayoutParams.FLAG_NOT_TOUCHABLE);
        require(initial.flags==LayoutParams.FLAG_NOT_TOUCHABLE && changes==3,"masked set ignored unselected bit");
        if ("flags-error".equals(mode)) w.addFlags(LayoutParams.FLAG_FULLSCREEN);
        try { w.addFlags(LayoutParams.FLAG_FULLSCREEN); throw new AssertionError("unsupported fullscreen accepted"); }
        catch (UnsupportedOperationException refused) { }
        require(initial.flags==LayoutParams.FLAG_NOT_TOUCHABLE && changes==3,"refused flags mutated current attributes");
        if ("layout-error".equals(mode)) w.setLayout(10,20);
        try { w.setLayout(10,20); throw new AssertionError("unsupported window layout accepted"); }
        catch (UnsupportedOperationException refused) { }
        require(initial.width==-1 && initial.height==-1 && changes==3,"refused layout mutated attributes");
        w.clearFlags(LayoutParams.FLAG_NOT_TOUCHABLE);
        final Throwable[] workerFailure={null};
        Thread worker=new Thread(() -> { try { w.addFlags(LayoutParams.FLAG_NOT_TOUCHABLE); } catch (Throwable t) { workerFailure[0]=t; } });
        worker.start(); try { worker.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        require(workerFailure[0] instanceof IllegalStateException && initial.flags==0,"foreign thread mutation");
        setContentView(new View(this) { @Override protected void onDraw(Canvas c) { c.drawColor(0xff112233); } });
        if ("late-feature".equals(mode)) requestWindowFeature(Window.FEATURE_NO_TITLE);
        try { requestWindowFeature(Window.FEATURE_NO_TITLE); throw new AssertionError("late feature accepted"); }
        catch (IllegalStateException refused) { }
        require(changes==4,"unexpected callbacks");
        System.err.println("DDB authored window orientation and attributes verified");
    }
}
