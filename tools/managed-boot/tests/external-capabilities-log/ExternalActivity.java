package org.northloop.external;

import android.app.Activity;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.os.Bundle;
import android.util.DisplayMetrics;
import android.util.Log;
import android.view.View;
import java.util.concurrent.atomic.AtomicInteger;

public final class ExternalActivity extends Activity {
    private static void check(boolean ok,String message) { if (!ok) throw new AssertionError(message); }
    private static String repeat(int n) { StringBuilder b=new StringBuilder(); while(n-->0) b.append('x'); return b.toString(); }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        PackageManager pm=getPackageManager();
        ApplicationInfo info;
        try { info=pm.getApplicationInfo(getPackageName(),PackageManager.GET_META_DATA); }
        catch(PackageManager.NameNotFoundException e) { throw new AssertionError(e); }
        String mode=info.metaData.getString("cap-log-mode");
        System.err.println("authored capability/log mode " + mode);
        check(info.minSdkVersion==29 && info.targetSdkVersion==35,"actual manifest SDK bounds, not device identity");
        DisplayMetrics metrics=getResources().getDisplayMetrics();
        Configuration config=getResources().getConfiguration();
        check(metrics.widthPixels==32 && metrics.heightPixels==24 && metrics.densityDpi==160 && config.orientation==Configuration.ORIENTATION_LANDSCAPE,"software display actual");
        check(pm.hasSystemFeature(PackageManager.FEATURE_SCREEN_LANDSCAPE) && pm.hasSystemFeature(PackageManager.FEATURE_SCREEN_LANDSCAPE,0) && !pm.hasSystemFeature(PackageManager.FEATURE_SCREEN_LANDSCAPE,1),"display feature/version");
        String[] absent={PackageManager.FEATURE_SCREEN_PORTRAIT,PackageManager.FEATURE_TOUCHSCREEN,PackageManager.FEATURE_FAKETOUCH,PackageManager.FEATURE_CAMERA,PackageManager.FEATURE_MICROPHONE,PackageManager.FEATURE_BLUETOOTH,PackageManager.FEATURE_WIFI,"android.hardware.sensor.gyroscope","authored.unknown",null};
        for(String name:absent) check(!pm.hasSystemFeature(name) && !pm.hasSystemFeature(name,1),"unimplemented feature " + name);
        check(!Log.isLoggable("Fixture",Log.DEBUG) && Log.isLoggable("Fixture",Log.INFO) && !Log.isLoggable(repeat(65),Log.ERROR),"local level/tag filter");
        check(Log.v("Fixture","FILTERED_VERBOSE")==0 && Log.d("Fixture","FILTERED_DEBUG")==0,"filtered messages");
        check(Log.i("Fixture","info witness")>0 && Log.w("Fixture","warn\nline\r\t\u001b")>0 && Log.e("Fixture","error witness",new IllegalStateException("OMITTED_THROWABLE_SENTINEL"))>0 && Log.wtf("Fixture","assert witness")>0,"actual severity output");
        check(Log.println(Log.INFO,repeat(65),"OVERLONG_TAG_SENTINEL")==0 && Log.i("Fixture",repeat(1025))==0,"output bound");
        if ("priority".equals(mode)) Log.println(99,"Fixture","INVALID_PRIORITY_SENTINEL");
        if ("null-message".equals(mode)) Log.i("Fixture",null);
        AtomicInteger accepted=new AtomicInteger();
        Thread[] writers=new Thread[4];
        for(int i=0;i<writers.length;i++) {
            writers[i]=new Thread(() -> { for(int n=0;n<40;n++) if(Log.i("Budget","counted")>0) accepted.incrementAndGet(); });
            writers[i].start();
        }
        for(Thread writer:writers) {
            try { writer.join(4000L); } catch(InterruptedException e) { throw new AssertionError(e); }
            check(!writer.isAlive(),"diagnostic writer stopped");
        }
        check(accepted.get()==124 && !Log.isLoggable("Budget",Log.ERROR) && Log.e("Budget","OVER_BUDGET_SENTINEL")==0,"concurrent budget exhaustion");
        System.err.println("DDB authored capabilities and local diagnostic bounds verified");
        setContentView(new View(this) { @Override protected void onDraw(Canvas c) { c.drawColor(0xff112233); } });
    }
}
