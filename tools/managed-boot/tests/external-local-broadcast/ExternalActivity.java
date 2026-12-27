package org.northloop.external;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Looper;
import android.view.View;

public final class ExternalActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        BroadcastApplication app=(BroadcastApplication)getApplication();
        BroadcastApplication.require(app.a==1 && app.b==1 && app.c==0,"startup queued action match");
        BroadcastApplication.refused(() -> unregisterReceiver(app.first));
        BroadcastReceiver receiver=new BroadcastReceiver() {
            @Override public void onReceive(Context owner,Intent intent) {
                BroadcastApplication.require(owner==ExternalActivity.this && Looper.myLooper()==Looper.getMainLooper(),"wrong Activity registration context");
                BroadcastApplication.require(BroadcastApplication.ACTION.equals(intent.getAction()) && intent.getIntExtra("value",0)==2,"retired Activity received late broadcast");
                app.activity++;
            }
        };
        IntentFilter filter=new IntentFilter(BroadcastApplication.ACTION); filter.addAction(BroadcastApplication.LATE);
        registerReceiver(receiver,filter,RECEIVER_NOT_EXPORTED);
        sendBroadcast(app.event(BroadcastApplication.ACTION,2));
        BroadcastApplication.require(app.activity==0,"Activity callback delivered inline");
        setContentView(new View(this) { @Override protected void onDraw(Canvas canvas) {
            BroadcastApplication.require(app.a==2 && app.b==2 && app.c==1 && app.activity==1,"wrong actual broadcast recipients");
            canvas.drawColor(0xff112233);
            System.err.println("DDB authored local broadcast copies and receiver identity verified");
        } });
    }
    @Override protected void onDestroy() {
        super.onDestroy();
        BroadcastApplication app=(BroadcastApplication)getApplication();
        sendBroadcast(app.event(BroadcastApplication.LATE,3));
        BroadcastReceiver canceled=BroadcastApplication.unexpected();
        registerReceiver(canceled,new IntentFilter(BroadcastApplication.OTHER),RECEIVER_NOT_EXPORTED);
        for (int i=0;i<31;i++) sendBroadcast(app.event(BroadcastApplication.OTHER,i));
        try { sendBroadcast(app.event(BroadcastApplication.OTHER,99)); throw new AssertionError("broadcast queue limit accepted"); }
        catch (IllegalStateException expected) { }
        unregisterReceiver(canceled);
        BroadcastApplication.require(app.late==0,"late callback delivered inline");
    }
}
