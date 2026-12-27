import android.os.Looper;
import android.view.Choreographer;
import java.lang.reflect.Method;

/** Standalone actual main Looper lifetime, independent of Activity renderer. */
public final class ChoreographerTest {
    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    public static void main(String[] args) throws ReflectiveOperationException {
        Looper.RuntimeMain runtime = Looper.prepareMainLooperForRuntime();
        Choreographer frame = Choreographer.getInstance();
        Choreographer.FrameCallback removed = t -> { throw new AssertionError("removed frame ran"); };
        for (int i=0;i<4096;i++) frame.postFrameCallbackDelayed(removed, 10000L);
        try { frame.postFrameCallback(removed); throw new AssertionError("queue bound"); }
        catch (IllegalStateException expected) { }
        frame.removeFrameCallback(removed);
        // White-box seam: enqueue the exact same old nominal tick that an
        // externally suspended producer could enqueue after a later delivery.
        // This exercises the real Handler queue and owner dispatch, not a mock.
        Method enqueue = Choreographer.class.getDeclaredMethod("enqueueFrameAtTick", Choreographer.FrameCallback.class, long.class);
        enqueue.setAccessible(true);
        final long[] stamp={0L};
        final int[] calls={0};
        frame.postFrameCallback(new Choreographer.FrameCallback() {
            @Override public void doFrame(long now) {
                check(Looper.myLooper()==Looper.getMainLooper(), "main affinity");
                check(now<=System.nanoTime(), "frame time in future");
                if (++calls[0]==1) {
                    stamp[0]=now;
                    frame.postFrameCallback(this);
                } else {
                    check(now-stamp[0]>=16_000_000L, "next software frame");
                    try {
                        enqueue.invoke(frame, (Choreographer.FrameCallback) stale -> {
                            check(stale==now, "stale scheduled tick moved frame time backwards");
                            check(Looper.myLooper()==Looper.getMainLooper(), "stale owner affinity");
                            runtime.quit();
                        }, 16_666_667L);
                    } catch (ReflectiveOperationException e) { throw new AssertionError(e); }
                }
            }
        });
        Looper.loop();
        check(calls[0]==2,"main frame dispatch count");
        try { frame.postFrameCallback(removed); throw new AssertionError("terminated queue admitted post"); }
        catch (IllegalStateException expected) { }
        try { frame.postFrameCallbackDelayed(removed, Long.MAX_VALUE); throw new AssertionError("delay cap"); }
        catch (IllegalArgumentException expected) { }
        System.out.println("Choreographer real main Looper dispatch, cadence, stale tick clamp, queue bound and shutdown verified");
    }
}
