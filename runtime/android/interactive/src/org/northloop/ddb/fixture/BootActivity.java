package org.northloop.ddb.fixture;

import android.app.Activity;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Bundle;
import android.view.MotionEvent;
import android.view.View;

public final class BootActivity extends Activity {
    private static native int nativeBridgeRead();
    private static native int nativeBridgeTransform(int value);
    private static native void nativeBridgeReset();
    private static native int nativeBridge(int event, String witness);
    private boolean firstResume = true;

    private static void verifyTypedNativeMethods() {
        if (nativeBridgeRead() != 11) throw new IllegalStateException("initial native scalar");
        int input = Integer.MIN_VALUE + 41;
        int expected = Integer.rotateLeft(input, 5) ^ 0x51;
        if (nativeBridgeTransform(input) != expected || nativeBridgeRead() != expected) {
            throw new IllegalStateException("typed native integer result");
        }
        nativeBridgeReset();
        if (nativeBridgeRead() != -17) throw new IllegalStateException("typed native void side effect");
        System.err.println("DDB typed native Java assertions: integer argument, result, state, and void side effect passed");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        StartupWitness.activityOnCreate(this, state);
        verifyTypedNativeMethods();
        checked(17);
        final Paint paint = new Paint();
        paint.setColor(0xffd04020);
        setContentView(new View(this) {
            @Override
            protected void onDraw(Canvas canvas) {
                canvas.drawColor(0xff112233);
                canvas.drawRect(6, 5, 20, 17, paint);
            }
        });
    }

    @Override
    protected void onResume() {
        super.onResume();
        checked(firstResume ? 18 : 20);
        firstResume = false;
    }

    @Override
    protected void onPause() {
        checked(19);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        checked(22);
        super.onDestroy();
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        checked(1000000 + 100 * config.screenWidthDp + config.screenHeightDp);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        int x = (int) event.getX();
        int y = (int) event.getY();
        checked(100000 + 10000 * event.getActionMasked() + 100 * x + y);
        return true;
    }

    private static void checked(int event) {
        if (nativeBridge(event, (event & 1) == 0 ? "A\uD83D\uDE03" : "A\uD83D\uDE03Z") != 42) throw new IllegalStateException("native lifecycle dispatch failed");
    }
}
