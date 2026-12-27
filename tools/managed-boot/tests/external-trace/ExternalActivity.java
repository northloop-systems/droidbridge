package org.northloop.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Trace;
import android.view.View;

public final class ExternalActivity extends Activity {
    private volatile boolean completed;
    private volatile Throwable failure;

    private static void checkDisabled() {
        if (Trace.isEnabled()) throw new AssertionError("tracing enabled without backend");
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        checkDisabled();
        Trace.beginSection("outer");
        try {
            Trace.beginSection("inner|\n\0");
            try {
                Trace.setCounter("low", Long.MIN_VALUE);
                Trace.setCounter("high", Long.MAX_VALUE);
                Trace.beginAsyncSection("parallel", Integer.MIN_VALUE);
                Trace.beginAsyncSection("parallel", Integer.MAX_VALUE);
                Thread worker = new Thread(new Runnable() {
                    @Override public void run() {
                        try {
                            checkDisabled();
                            Trace.beginSection("worker");
                            Trace.endAsyncSection("parallel", Integer.MIN_VALUE);
                            Trace.endSection();
                            completed = true;
                        } catch (Throwable error) { failure = error; }
                    }
                });
                worker.start();
                try { worker.join(5000); }
                catch (InterruptedException interrupted) {
                    Thread.currentThread().interrupt();
                    throw new AssertionError(interrupted);
                }
                if (!completed || failure != null || worker.isAlive()) throw new AssertionError("worker trace failed", failure);
                Trace.endAsyncSection("parallel", Integer.MAX_VALUE);
                // AOSP does not inspect names when tracing is disabled. Check
                // the boundary and invalid inputs without implying enabled behavior.
                Trace.beginSection(new String(new char[127]));
                Trace.endSection();
                Trace.beginSection(new String(new char[128]));
                Trace.endSection();
                Trace.beginSection(null);
                Trace.endSection();
                Trace.beginAsyncSection(null, 0);
                Trace.endAsyncSection(null, 0);
                Trace.setCounter(null, 0);
            } finally { Trace.endSection(); }
        } finally { Trace.endSection(); }
        checkDisabled();
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {
                checkDisabled();
                canvas.drawColor(0xff112233);
            }
        });
    }

    @Override protected void onPause() {
        checkDisabled();
        Trace.beginSection("pause");
        try { super.onPause(); } finally { Trace.endSection(); }
    }

    @Override protected void onDestroy() {
        checkDisabled();
        Trace.beginSection("destroy");
        try { super.onDestroy(); } finally { Trace.endSection(); }
    }
}
