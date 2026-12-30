package ddb.runtime;

import android.app.Activity;
import android.graphics.Rect;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;

/**
 * Brings what the user does in the window to the app. The window writes records of three numbers
 * (runtime/graphics/live.hpp): what happened, and where, or which key and what it typed.
 */
final class Input {
    private static final int DOWN = 0, UP = 1, DRAG = 2, HOVER = 7, SCROLL = 8, KEY_DOWN = 16, KEY_UP = 17, RESIZE = 32;
    private static final int RECORD = 12;

    private static final class Record {
        final int what;
        final int first;
        final int second;
        Record(int what, int first, int second) {
            this.what = what;
            this.first = first;
            this.second = second;
        }
    }
    /** A key that is down. */
    private static final class Held {
        final long since;
        int repeats;
        Held(long since) { this.since = since; }
    }

    private final Supplier<Activity> front;
    private final List<Record> waiting = new ArrayList<>();
    private final Map<Integer, Held> held = new HashMap<>();
    /** Those that are down in the window, which the app may not know yet. */
    private final Set<Integer> pressed = new HashSet<>();
    private long touchedSince;
    private float x;
    private float y;

    Input(Supplier<Activity> front) { this.front = front; }

    /** Reads on a thread of its own, until the window is gone. */
    static void start(Path pipe) {
        Input input = new Input(Screens::front);
        Thread reader = new Thread(() -> {
            try (DataInputStream in = new DataInputStream(Files.newInputStream(pipe))) {
                input.read(in);
            } catch (IOException broken) {
                System.err.println("DDB the app does not hear of clicks and keys any more: " + broken);
            }
        }, "ddb-input");
        reader.setDaemon(true);
        reader.start();
    }

    void read(DataInputStream in) throws IOException {
        Handler main = new Handler(Looper.getMainLooper());
        byte[] bytes = new byte[RECORD];
        while (true) {
            try {
                in.readFully(bytes);
            } catch (EOFException closed) {
                return;
            }
            ByteBuffer record = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
            boolean first;
            synchronized (waiting) {
                first = waiting.isEmpty();
                waiting.add(new Record(record.getInt(), record.getInt(), record.getInt()));
            }
            if (first) main.post(this::deliver);
        }
    }

    /** All that came since the last time. Of many moves in a row, the last one counts. */
    private void deliver() {
        List<Record> now;
        synchronized (waiting) {
            now = new ArrayList<>(waiting);
            waiting.clear();
        }
        for (int i = 0; i < now.size(); i++) {
            Record each = now.get(i);
            boolean moves = each.what == DRAG || each.what == HOVER;
            if (moves && i + 1 < now.size() && now.get(i + 1).what == each.what) continue;
            Activity activity = front.get();
            if (activity != null) give(activity, each);
        }
    }

    private void give(Activity activity, Record record) {
        long time = SystemClock.uptimeMillis();
        if (record.what == KEY_DOWN || record.what == KEY_UP) {
            ask(activity, record, time);
            return;
        }
        if (record.what == RESIZE) {
            if (Patch.current() != null) Patch.current().resize(new int[] {record.first, record.second});
            return;
        }
        float first = Float.intBitsToFloat(record.first), second = Float.intBitsToFloat(record.second);
        if (Float.isNaN(first) || Float.isInfinite(first) || Float.isNaN(second) || Float.isInfinite(second)) return;
        if (record.what == SCROLL) {
            activity.dispatchGenericMotionEvent(MotionEvent.ddbPointer(time, time, MotionEvent.ACTION_SCROLL, x, y, second));
            return;
        }
        if (record.what != DOWN && record.what != UP && record.what != DRAG && record.what != HOVER) return;
        place(activity, first, second);
        if (record.what == HOVER) {
            activity.dispatchGenericMotionEvent(MotionEvent.ddbPointer(time, time, MotionEvent.ACTION_HOVER_MOVE, x, y, 0));
            return;
        }
        if (record.what == DOWN) {
            touchedSince = time;
            activity.onUserInteraction();
        }
        activity.dispatchTouchEvent(MotionEvent.ddbPointer(touchedSince, time, record.what, x, y, 0));
    }

    /**
     * The window counts in the app's own picture, which may be smaller than the view that shows it.
     */
    private void place(Activity activity, float pictureX, float pictureY) {
        x = pictureX;
        y = pictureY;
        SurfaceView shown = picture(activity.getWindow().getDecorView());
        if (shown == null) return;
        Rect frame = shown.getHolder().getSurfaceFrame();
        int[] corner = new int[2];
        shown.getLocationInWindow(corner);
        x = corner[0] + pictureX * shown.getWidth() / frame.width();
        y = corner[1] + pictureY * shown.getHeight() / frame.height();
    }
    private static SurfaceView picture(View in) {
        if (in == null || in.getVisibility() != View.VISIBLE) return null;
        if (in instanceof SurfaceView && !((SurfaceView) in).getHolder().getSurfaceFrame().isEmpty()) return (SurfaceView) in;
        SurfaceView found = null;
        if (in instanceof ViewGroup) for (int i = 0; found == null && i < ((ViewGroup) in).getChildCount(); i++) found = picture(((ViewGroup) in).getChildAt(i));
        return found;
    }

    /** If the app has a patch, that sees new keys first. */
    private void ask(Activity activity, Record record, long time) {
        int code = record.first & 0xffff, meta = record.first >>> 16;
        boolean fresh = record.what == KEY_DOWN ? pressed.add(code) : pressed.remove(code) && record.what == KEY_DOWN;
        Patch patch = Patch.current();
        if (patch == null) {
            key(activity, record, time, false);
            return;
        }
        Handler main = new Handler(Looper.getMainLooper());
        if (!fresh) {
            patch.after(() -> main.post(() -> key(activity, record, time, false)));
            return;
        }
        View field = activity.getCurrentFocus();
        boolean typing = field instanceof EditText;
        boolean enters = typing && ((EditText) field).isSingleLine() && (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER);
        patch.key(code, meta, typing, hidden -> main.post(() -> {
            if (!hidden && enters) {
                patch.submit(more -> main.post(() -> key(activity, record, time, more)));
                return;
            }
            key(activity, record, time, hidden);
            // The patch did what the field was for.
            if (hidden && typing && code == KeyEvent.KEYCODE_ESCAPE)
                for (int action : new int[] {KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP}) activity.dispatchKeyEvent(KeyEvent.ddbTyped(time, time, action, KeyEvent.KEYCODE_BACK, 0, 0, 0));
        }));
    }

    /** The key's number is in the lower half of the first number, and what else is held in the upper one. */
    private void key(Activity activity, Record record, long time, boolean hidden) {
        int code = record.first & 0xffff, meta = record.first >>> 16;
        boolean down = record.what == KEY_DOWN;
        Held key = held.get(code);
        // One that was pressed before the app could hear of it.
        if (key == null && !down) return;
        if (key == null) {
            key = new Held(time);
            // Those without a number are not released.
            if (code != KeyEvent.KEYCODE_UNKNOWN) held.put(code, key);
            activity.onUserInteraction();
        } else if (down) key.repeats++;
        else held.remove(code);
        if (hidden) return;
        KeyEvent event = KeyEvent.ddbTyped(key.since, time, down ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP, code, down ? key.repeats : 0, meta, record.second);
        // Android goes back when no part of an app wants the escape key.
        if (!activity.dispatchKeyEvent(event) && code == KeyEvent.KEYCODE_ESCAPE) activity.dispatchKeyEvent(event.ddbAs(KeyEvent.KEYCODE_BACK));
    }
}
