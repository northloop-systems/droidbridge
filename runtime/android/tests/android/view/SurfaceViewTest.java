package android.view;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.os.Handler;
import android.os.Looper;
import android.widget.FrameLayout;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class SurfaceViewTest {
    private static final List<String> EVENTS = new ArrayList<>();
    private static Context context;
    private static Window window;
    private static SurfaceView view;

    private static class Listener implements SurfaceHolder.Callback {
        @Override public void surfaceCreated(SurfaceHolder holder) { EVENTS.add("created " + holder.isCreating() + holder.getSurface().isValid()); }
        @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            Check.equal(List.of(width, height), List.of(holder.getSurfaceFrame().width(), holder.getSurfaceFrame().height()));
            EVENTS.add("changed " + format + " " + width + "x" + height);
        }
        @Override public void surfaceDestroyed(SurfaceHolder holder) { EVENTS.add("destroyed " + holder.getSurface().isValid()); }
    }
    private static SurfaceHolder show() {
        context = TestApp.start();
        window = new Window(context);
        view = new SurfaceView(context);
        view.getHolder().addCallback(new Listener());
        window.setContentView(view);
        Check.that(!view.getHolder().getSurface().isValid() && EVENTS.isEmpty(), "there is no surface before the window");
        window.ddbShow();
        expect("created truetrue", "changed 1 1280x720");
        return view.getHolder();
    }
    private static void expect(String... events) {
        Check.equal(List.of(events), EVENTS);
        EVENTS.clear();
    }

    static void comesAndGoesWithTheWindow() {
        SurfaceHolder holder = show();
        Surface surface = holder.getSurface();
        Check.equal(((long) surface.getGenerationId() << 32) | 1280L << 16 | 720, surface.ddbGeometrySnapshot());
        window.ddbHide();
        expect("destroyed true");
        Check.that(!surface.isValid() && surface.ddbGeometrySnapshot() == 0 && holder.getSurfaceFrame().width() == 0, "it is gone");
        window.ddbShow();
        expect("created truetrue", "changed 1 1280x720");
        Check.that(holder.getSurface() != surface && holder.getSurface().getGenerationId() > surface.getGenerationId(), "a new one");
    }

    static void changesItsSize() {
        SurfaceHolder holder = show();
        Surface surface = holder.getSurface();
        holder.setFixedSize(640, 360);
        expect("changed 1 640x360");
        holder.setFixedSize(640, 360);
        view.setLayoutParams(new ViewGroup.LayoutParams(100, 100));
        expect();
        holder.setSizeFromLayout();
        expect("changed 1 100x100");
        Check.equal(surface, holder.getSurface());
        view.setLayoutParams(new ViewGroup.LayoutParams(0, 100));
        expect("destroyed true");
        view.setLayoutParams(new ViewGroup.LayoutParams(5, 100));
        expect("created truetrue", "changed 1 5x100");
        for (int[] wrong : new int[][] {{0, 1}, {1, 0}, {2049, 1}, {1, 2049}})
            Check.fails(IllegalArgumentException.class, "surface size", () -> holder.setFixedSize(wrong[0], wrong[1]));
        holder.setFormat(PixelFormat.OPAQUE);
        Check.fails(UnsupportedOperationException.class, "surface format 4", () -> holder.setFormat(4));
        expect();
    }

    static void theAppMayReleaseItItself() {
        SurfaceHolder holder = show();
        holder.getSurface().release();
        holder.getSurface().release();
        Check.fails(IllegalStateException.class, "surface is gone", () -> holder.getSurface().resize(1, 1));
        view.setLayoutParams(new ViewGroup.LayoutParams(5, 6));
        expect("destroyed false", "created truetrue", "changed 1 5x6");
    }

    static void callbacksCannotChangeTheWindow() {
        SurfaceHolder holder = show();
        holder.addCallback(new Listener() {
            @Override public void surfaceDestroyed(SurfaceHolder same) { holder.setFixedSize(1, 1); }
        });
        Surface surface = holder.getSurface();
        Check.fails(IllegalStateException.class, "not in a surface callback", window::ddbHide);
        Check.that(!surface.isValid() && !Window.dispatching, "it is gone all the same");
    }

    static void callbacksCanLeave() {
        SurfaceHolder holder = show();
        Listener second = new Listener();
        holder.addCallback(second);
        holder.addCallback(second);
        holder.setFixedSize(1, 1);
        expect("changed 1 1x1", "changed 1 1x1");
        holder.removeCallback(second);
        holder.setFixedSize(2, 2);
        expect("changed 1 2x2");
        Check.fails(NullPointerException.class, "callback", () -> holder.addCallback(null));
    }

    static void aFailureLeavesNoSurface() {
        show();
        SurfaceView failing = new SurfaceView(context);
        failing.getHolder().addCallback(new Listener() {
            @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) { throw new ArithmeticException("no"); }
        });
        FrameLayout decor = (FrameLayout) window.getDecorView();
        Check.fails(ArithmeticException.class, "no", () -> decor.addView(failing));
        Check.that(!failing.isAttachedToWindow() && failing.getParent() == null && !failing.getHolder().getSurface().isValid(), "it was not added");
        Check.equal(1, decor.getChildCount());
    }

    static void allAreTakenAwayWhenOneFails() {
        show();
        FrameLayout decor = (FrameLayout) window.getDecorView();
        for (String name : new String[] {"a", "b"}) {
            SurfaceView failing = new SurfaceView(context);
            failing.getHolder().addCallback(new Listener() {
                @Override public void surfaceDestroyed(SurfaceHolder holder) { throw new ArithmeticException(name); }
            });
            decor.addView(failing);
        }
        SurfaceView last = new SurfaceView(context);
        decor.addView(last);
        Check.equal("b", Check.fails(ArithmeticException.class, "a", window::ddbHide).getSuppressed()[0].getMessage());
        Check.that(!last.isAttachedToWindow() && !last.getHolder().getSurface().isValid(), "the last one too");
    }

    static void thereAreOnlySoMany() {
        List<Surface> all = new ArrayList<>();
        for (int i = 0; i < 16; i++) all.add(Surface.acquire(1, 1));
        Check.fails(IllegalStateException.class, "too many surfaces", () -> Surface.acquire(1, 1));
        all.get(0).release();
        Check.equal(17, Surface.acquire(2048, 2048).getGenerationId());
        all.get(1).release();
        for (int[] wrong : new int[][] {{0, 1}, {1, 0}, {2049, 1}, {1, 2049}})
            Check.fails(IllegalArgumentException.class, "surface size", () -> Surface.acquire(wrong[0], wrong[1]));
        Check.equal(18, Surface.acquire(1, 1).getGenerationId());
    }

    static void thereIsNoPictureToCopy() {
        show();
        int[] found = {0};
        Handler handler = new Handler(Looper.getMainLooper());
        PixelCopy.request(view, Bitmap.createBitmap(1, 2, Bitmap.Config.ARGB_8888), result -> found[0] = result, handler);
        Check.equal(0, found[0]);
        handler.post(() -> { throw new ArithmeticException("enough"); });
        Check.fails(ArithmeticException.class, "enough", Looper::loop);
        Check.equal(PixelCopy.ERROR_SOURCE_NO_DATA, found[0]);
        Check.fails(NullPointerException.class, "destination", () -> PixelCopy.request(view, null, result -> { }, handler));
    }
}
