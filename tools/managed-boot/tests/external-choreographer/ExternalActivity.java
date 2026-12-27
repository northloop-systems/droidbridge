package org.northloop.external;

import android.app.Activity;
import android.content.pm.PackageManager;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.Choreographer;
import android.view.View;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

public final class ExternalActivity extends Activity {
    private static void check(boolean ok, String message) { if (!ok) throw new AssertionError(message); }
    private static void await(CountDownLatch latch) {
        try { check(latch.await(4, TimeUnit.SECONDS), "callback deadline"); }
        catch (InterruptedException e) { throw new AssertionError(e); }
    }
    private static void join(Thread thread) {
        try { thread.join(4000L); check(!thread.isAlive(), "thread teardown"); }
        catch (InterruptedException e) { throw new AssertionError(e); }
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        String mode;
        try { mode=getPackageManager().getApplicationInfo(getPackageName(),PackageManager.GET_META_DATA).metaData.getString("frame-mode"); }
        catch (PackageManager.NameNotFoundException e) { throw new AssertionError(e); }
        System.err.println("authored frame callback mode " + mode);
        Choreographer main = Choreographer.getInstance();
        check(main==Choreographer.getInstance(), "main singleton");
        Choreographer.FrameCallback impossible = t -> { throw new AssertionError("unexpected callback"); };
        main.postFrameCallbackDelayed(impossible, 10000L);
        main.removeFrameCallback(impossible);
        CountDownLatch ready = new CountDownLatch(1), release = new CountDownLatch(1), done = new CountDownLatch(1);
        AtomicReference<Choreographer> workerFrame = new AtomicReference<>();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        HandlerThread worker = new HandlerThread("software-frame-worker");
        worker.setUncaughtExceptionHandler((thread, error) -> { failure.set(error); done.countDown(); });
        worker.start();
        Handler handler = new Handler(worker.getLooper());
        check(handler.post(() -> {
            Choreographer c=Choreographer.getInstance();
            check(c==Choreographer.getInstance() && c!=main, "distinct owner singleton");
            workerFrame.set(c);
            ready.countDown();
            await(release);
        }), "worker setup");
        await(ready);
        Choreographer c=workerFrame.get();
        final long[] first={0};
        final StringBuilder trace=new StringBuilder();
        final int[] repeats={0};
        Choreographer.FrameCallback repeat = new Choreographer.FrameCallback() {
            @Override public void doFrame(long t) {
                check(Thread.currentThread()==worker && Choreographer.getInstance()==c, "frame owner affinity");
                check(t<=System.nanoTime(), "frame timestamp is not future");
                repeats[0]++;
                if (repeats[0]==1) { first[0]=t; trace.append('A'); c.postFrameCallback(this); }
                else { check(t>first[0] && t-first[0]>=16_000_000L, "monotonic cadence"); trace.append('R'); }
            }
        };
        // Cross-thread posting/removal must execute on the worker owner.
        c.postFrameCallbackDelayed(impossible, 80L);
        c.postFrameCallbackDelayed(impossible, 80L);
        c.removeFrameCallback(impossible);
        c.postFrameCallback(repeat);
        c.postFrameCallback(t -> {
            check(Thread.currentThread()==worker && first[0]!=0 && t>=first[0], "ordered second callback");
            trace.append('B');
            if ("failure".equals(mode)) throw new IllegalStateException("authored frame callback failure");
        });
        c.postFrameCallbackDelayed(t -> {
            check("ABR".contentEquals(trace) && repeats[0]==2, "callback order and one shot: " + trace);
            c.postFrameCallbackDelayed(impossible, 10000L);
            done.countDown();
        }, 250L);
        release.countDown();
        await(done);
        worker.quit(); join(worker);
        if (failure.get()!=null) throw new IllegalStateException("worker frame callback failed", failure.get());
        try { c.postFrameCallback(impossible); throw new AssertionError("closed queue admitted callback"); }
        catch (IllegalStateException expected) { }
        Thread unprepared=new Thread(() -> {
            try { Choreographer.getInstance(); failure.set(new AssertionError("unprepared owner admitted")); }
            catch (IllegalStateException expected) { }
        });
        unprepared.start(); join(unprepared); check(failure.get()==null,"unprepared owner check");
        main.postFrameCallbackDelayed(impossible, 10000L); // ordinary managed shutdown discards future work.
        System.err.println("DDB authored Choreographer verified software callbacks and worker teardown");
        setContentView(new View(this) { @Override protected void onDraw(Canvas canvas) { canvas.drawColor(0xff112233); } });
    }
}
