package android.view;

import android.os.Handler;
import android.os.Looper;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class ChoreographerTest {
    private static final long FRAME = 1_000_000_000L / 60;

    static void tellsWhenToDraw() {
        Check.fails(IllegalStateException.class, "must have a looper", Choreographer::getInstance);
        Looper.prepare();
        Choreographer frames = Choreographer.getInstance();
        Check.equal(frames, Choreographer.getInstance());
        List<Long> times = new ArrayList<>();
        List<String> once = new ArrayList<>();
        Choreographer.FrameCallback removed = time -> once.add("removed");
        frames.postFrameCallback(new Choreographer.FrameCallback() {
            @Override public void doFrame(long time) {
                times.add(time);
                if (times.size() < 6) frames.postFrameCallback(this);
                else new Handler().post(() -> Looper.myLooper().quit());
            }
        });
        frames.postFrameCallback(time -> once.add("first " + (time == times.get(0))));
        frames.postFrameCallbackDelayed(time -> once.add("later " + (time > times.get(0))), 40);
        frames.postFrameCallback(removed);
        frames.removeFrameCallback(removed);
        long start = System.nanoTime();
        Looper.loop();
        Check.equal(java.util.Arrays.asList("first true", "later true"), once);
        for (int i = 1; i < times.size(); i++) Check.equal(0L, (times.get(i) - times.get(i - 1)) % FRAME);
        Check.that(System.nanoTime() - start >= 4 * FRAME, "not faster than the screen");
    }
}
