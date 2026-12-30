package ddb.runtime;

import android.app.Activity;
import android.app.Application;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceView;
import android.view.View;
import android.widget.FrameLayout;
import ddb.testing.Check;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.List;

final class InputTest {
    private static final int DOWN = 0, UP = 1, DRAG = 2, HOVER = 7, SCROLL = 8, KEY_DOWN = 16, KEY_UP = 17, RESIZE = 32;
    private static final List<String> EVENTS = new ArrayList<>();
    /** The main looper does not let an app stop it. */
    private static final class Done extends RuntimeException { }
    private static boolean wantsKeys = true;
    private static Activity shown;

    public static final class Screen extends Activity {
        @Override public void onUserInteraction() { EVENTS.add("user"); }
        @Override public boolean dispatchTouchEvent(MotionEvent event) { EVENTS.add(tell(event)); return true; }
        @Override public boolean dispatchGenericMotionEvent(MotionEvent event) { EVENTS.add(tell(event) + " " + event.getAxisValue(MotionEvent.AXIS_VSCROLL)); return true; }
        @Override public boolean dispatchKeyEvent(KeyEvent event) {
            EVENTS.add("key " + event.getAction() + " " + event.getKeyCode() + " " + event.getRepeatCount() + " " + event.getMetaState() + " " + event.getUnicodeChar());
            return wantsKeys;
        }
        private static String tell(MotionEvent event) { return event.getAction() + " " + event.getX() + " " + event.getY(); }
    }

    private static Activity screen(View content) {
        Application application = (Application) content.getContext();
        Screen screen = new Screen();
        screen.ddbAttach(application, application, new Intent(application, Screen.class));
        screen.setContentView(content);
        screen.getWindow().ddbShow();
        return shown = screen;
    }

    /** What the app hears of these records, that all came at once. */
    private static void gives(List<String> expected, int... numbers) throws IOException {
        ByteBuffer bytes = ByteBuffer.allocate(4 * numbers.length).order(ByteOrder.LITTLE_ENDIAN);
        for (int each : numbers) bytes.putInt(each);
        input.read(new DataInputStream(new ByteArrayInputStream(bytes.array())));
        Handler main = new Handler(Looper.getMainLooper());
        main.post(() -> { throw new Done(); });
        Check.fails(Done.class, "", Looper::loop);
        Check.equal(expected, EVENTS);
        EVENTS.clear();
    }
    private static final Input input = new Input(() -> shown);
    private static int f(float value) { return Float.floatToIntBits(value); }

    static void thePointerTouchesTheScreen() throws IOException {
        screen(new FrameLayout(TestApp.start()));
        gives(List.of("7 3.0 4.0 0.0", "user", "0 5.0 6.0", "2 9.0 8.0", "1 9.0 8.0", "8 9.0 8.0 -2.0"),
                HOVER, f(1), f(2), HOVER, f(3), f(4), DOWN, f(5), f(6), DRAG, f(7), f(7), DRAG, f(9), f(8), UP, f(9), f(8),
                SCROLL, f(0), f(-2), RESIZE, 100, 100, 99, f(1), f(1), DOWN, f(Float.NaN), f(1), DOWN, f(1), f(Float.POSITIVE_INFINITY));
    }

    static void placesAreThoseOfTheViewAndNotOfItsPicture() throws IOException {
        Context context = TestApp.start();
        FrameLayout group = new FrameLayout(context);
        SurfaceView hidden = new SurfaceView(context), picture = new SurfaceView(context);
        hidden.setVisibility(View.GONE);
        picture.getHolder().setFixedSize(320, 180);
        group.addView(hidden);
        group.addView(picture, new FrameLayout.LayoutParams(640, 360, android.view.Gravity.RIGHT | android.view.Gravity.BOTTOM));
        screen(group);
        gives(List.of("user", "0 640.0 360.0", "1 1280.0 720.0"), DOWN, f(0), f(0), UP, f(320), f(180));
    }

    static void keysRepeatUntilTheyAreReleased() throws IOException {
        screen(new View(TestApp.start()));
        int a = KeyEvent.KEYCODE_A, shift = KeyEvent.META_SHIFT_ON;
        // The last two were never pressed, as far as the app knows, or have no number.
        gives(List.of("user", "key 0 29 0 1 228", "key 0 29 1 1 228", "key 1 29 0 1 0", "user", "key 0 0 0 0 233", "user", "key 0 0 0 0 233"),
                KEY_DOWN, a | shift << 16, 228, KEY_DOWN, a | shift << 16, 228, KEY_UP, a | shift << 16, 0, KEY_UP, KeyEvent.KEYCODE_Z, 0,
                KEY_DOWN, 0, 233, KEY_DOWN, 0, 233);
    }

    static void escapeGoesBackIfNobodyWantsIt() throws IOException {
        screen(new View(TestApp.start()));
        wantsKeys = false;
        gives(List.of("user", "key 0 111 0 0 0", "key 0 4 0 0 0", "key 1 111 0 0 0", "key 1 4 0 0 0", "user", "key 0 29 0 0 97"),
                KEY_DOWN, KeyEvent.KEYCODE_ESCAPE, 0, KEY_UP, KeyEvent.KEYCODE_ESCAPE, 0, KEY_DOWN, KeyEvent.KEYCODE_A, 'a');
    }

    static void nothingHappensWithoutAScreen() throws IOException {
        TestApp.start();
        gives(List.of(), DOWN, f(1), f(1), KEY_DOWN, KeyEvent.KEYCODE_A, 'a');
    }
}
