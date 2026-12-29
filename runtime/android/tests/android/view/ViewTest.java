package android.view;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.widget.FrameLayout;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class ViewTest {
    private static final ViewGroup.LayoutParams FULL = new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);

    private static void hasSize(View view, int width, int height) { Check.equal(List.of(width, height), List.of(view.getWidth(), view.getHeight())); }

    static void sizesComeFromTheWindow() {
        Context context = TestApp.start();
        Window window = new Window(context);
        FrameLayout group = new FrameLayout(context);
        View full = new View(context), small = new View(context);
        group.addView(full);
        group.addView(small, new FrameLayout.LayoutParams(10, 20, 3));
        window.setContentView(group);
        hasSize(full, 0, 0);
        window.ddbShow();
        hasSize(group, 1280, 720);
        hasSize(full, 1280, 720);
        hasSize(small, 10, 20);
        Check.that(small.isAttachedToWindow() && small.getParent() == group && group.getParent() == window.getDecorView(), "all are in the window");
        group.setLayoutParams(new ViewGroup.LayoutParams(100, 50));
        hasSize(full, 100, 50);
        View late = new View(context);
        group.addView(late, FULL);
        hasSize(late, 100, 50);
        window.ddbHide();
        hasSize(small, 0, 0);
        Check.that(!small.isAttachedToWindow() && small.getParent() == group, "it stays with its parent");
        window.ddbShow();
        hasSize(small, 10, 20);
        Check.fails(IllegalStateException.class, "already attached", window::ddbShow);
    }

    static void layoutParamsAreCopies() {
        View view = new View(TestApp.start());
        Check.equal(null, view.getLayoutParams());
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(1, 2, 3);
        view.setLayoutParams(params);
        params.width = 99;
        view.getLayoutParams().height = 99;
        FrameLayout.LayoutParams found = (FrameLayout.LayoutParams) view.getLayoutParams();
        Check.equal(List.of(1, 2, 3), List.of(found.width, found.height, found.gravity));
        Check.equal(FrameLayout.LayoutParams.UNSPECIFIED_GRAVITY, new FrameLayout.LayoutParams(1, 2).gravity);
        for (int wrong : new int[] {-3, 2049})
            Check.fails(IllegalArgumentException.class, "view size " + wrong, () -> view.setLayoutParams(new ViewGroup.LayoutParams(wrong, 1)));
        Check.fails(NullPointerException.class, "params", () -> view.setLayoutParams(null));
        Check.equal(1, view.getLayoutParams().width);
    }

    static void groupsHoldEachViewOnce() {
        Context context = TestApp.start();
        FrameLayout group = new FrameLayout(context), inner = new FrameLayout(context);
        View first = new View(context), second = new View(context);
        group.addView(first);
        group.addView(second);
        group.addView(inner);
        Check.fails(IllegalStateException.class, "already has a parent", () -> inner.addView(first));
        Check.fails(IllegalArgumentException.class, "another context", () -> group.addView(new View(TestApp.context())));
        Check.fails(IllegalArgumentException.class, "another context", () -> group.addView(null, FULL));
        Check.fails(NullPointerException.class, "params", () -> group.addView(new View(context), null));
        Check.fails(IllegalArgumentException.class, "inside itself", () -> inner.addView(group));
        Check.fails(IllegalArgumentException.class, "inside itself", () -> { FrameLayout alone = new FrameLayout(context); alone.addView(alone, FULL); });
        group.bringChildToFront(first);
        Check.equal(first, group.getChildAt(2));
        group.bringChildToFront(new View(context));
        Check.equal(3, group.getChildCount());
        Check.that(group.getChildAt(-1) == null && group.getChildAt(3) == null, "no others");
        inner.removeView(first);
        Check.equal(group, first.getParent());
        group.removeView(first);
        Check.equal(null, first.getParent());
        group.removeAllViews();
        Check.equal(0, group.getChildCount());
        inner.addView(first);
    }

    static void theFocusGoesToTheFirstThatWantsIt() {
        Context context = TestApp.start();
        FrameLayout group = new FrameLayout(context);
        View no = new View(context), yes = new View(context);
        group.addView(no);
        group.addView(yes);
        Check.that(!group.requestFocus() && !group.hasFocus(), "nobody wants it");
        yes.setFocusableInTouchMode(true);
        Check.that(group.requestFocus() && group.hasFocus() && yes.isFocused() && !group.isFocused(), "one does");
        yes.clearFocus();
        Check.that(!yes.hasFocus(), "it can be given back");
        yes.setFocusableInTouchMode(false);
        Check.that(yes.requestFocus(), "that does not take back that it can have it");
        group.setFocusable(true);
        Check.that(group.requestFocus() && group.isFocused() && group.hasFocus(), "the group itself comes first");
    }

    static void keepsWhatItIsTold() {
        Context context = TestApp.start();
        List<String> drawn = new ArrayList<>();
        View view = new View(context) {
            @Override protected void onDraw(Canvas target) {
                target.drawColor(1);
                target.drawRect(0, 0, 1, 1, new Paint());
                drawn.add("drawn");
            }
        };
        Check.equal(View.NO_ID, view.getId());
        view.setId(5);
        view.setSystemUiVisibility(6);
        view.setContentDescription("text");
        view.setBackgroundColor(1);
        Check.equal(List.of(5, 6, "text"), List.of(view.getId(), view.getSystemUiVisibility(), view.getContentDescription()));
        Check.that(view.getContext() == context && view.getResources() == context.getResources(), "its context");
        FrameLayout group = new FrameLayout(context);
        group.addView(view);
        group.draw(new Canvas());
        Check.equal(List.of("drawn"), drawn);
        Check.fails(IllegalArgumentException.class, "requires a context", () -> new View(null));
    }

    static void onlyTheMainThreadChangesViews() {
        Context context = TestApp.context();
        View view = new View(context);
        Check.fails(IllegalStateException.class, "main thread", () -> view.setLayoutParams(FULL));
        Check.fails(IllegalStateException.class, "main thread", () -> new Window(context).ddbShow());
    }

    static void theWindowHasOneContent() {
        Context context = TestApp.start();
        Window window = new Window(context);
        ViewGroup decor = (ViewGroup) window.getDecorView();
        View first = new View(context), second = new View(context), over = new View(context);
        window.setContentView(first);
        window.setContentView(first);
        window.addContentView(over, FULL);
        Check.equal(2, decor.getChildCount());
        Check.fails(IllegalArgumentException.class, "another context", () -> window.setContentView(null));
        Check.equal(2, decor.getChildCount());
        window.setContentView(second);
        Check.that(decor.getChildCount() == 1 && first.getParent() == null && over.getParent() == null, "only the new one is there");
        window.setFlags(0b110, 0b011);
        window.addFlags(0b1000);
        Check.equal(0b1010, window.getAttributes().flags);
        window.clearFlags(0b0010);
        Check.equal(0b1000, window.getAttributes().flags);
        WindowManager.LayoutParams attributes = new WindowManager.LayoutParams();
        window.setAttributes(attributes);
        Check.equal(attributes, window.getAttributes());
        Check.equal(-1f, attributes.screenBrightness);
    }

    static void theDisplayIsTheWindow() {
        System.setProperty("ddb.display", "800x600");
        Display display = new Window(TestApp.start()).getWindowManager().getDefaultDisplay();
        Check.equal(List.of(0, Surface.ROTATION_0, 800, 600), List.of(display.getDisplayId(), display.getRotation(), display.getWidth(), display.getHeight()));
        android.util.DisplayMetrics metrics = new android.util.DisplayMetrics();
        display.getRealMetrics(metrics);
        Check.equal(List.of(800, 600, 160, 1f, 1f, 160f, 160f), List.of(metrics.widthPixels, metrics.heightPixels, metrics.densityDpi,
                metrics.density, metrics.scaledDensity, metrics.xdpi, metrics.ydpi));
        Display.Mode mode = display.getSupportedModes()[0];
        Check.equal(List.of(1, 800, 600, 60f), List.of(mode.getModeId(), mode.getPhysicalWidth(), mode.getPhysicalHeight(), mode.getRefreshRate()));
        Check.equal(1, display.getSupportedModes().length);
    }

    static void eventsAreChecked() {
        MotionEvent touch = new MotionEvent(MotionEvent.ACTION_MOVE, 1.5f, 2);
        Check.equal(List.of(2, 2, 1.5f, 2f), List.of(touch.getAction(), touch.getActionMasked(), touch.getX(), touch.getY()));
        Check.that(touch.isFromSource(InputDevice.SOURCE_TOUCHSCREEN) && !touch.isFromSource(InputDevice.SOURCE_KEYBOARD), "a touch");
        KeyEvent key = new KeyEvent(KeyEvent.ACTION_UP, 7);
        Check.equal(List.of(1, 7, InputDevice.SOURCE_KEYBOARD), List.of(key.getAction(), key.getKeyCode(), key.getSource()));
        for (float[] wrong : new float[][] {{-1, 0, 0}, {3, 0, 0}, {0, -1, 0}, {0, 0, -1}, {0, Float.NaN, 0}, {0, 0, Float.POSITIVE_INFINITY}})
            Check.fails(IllegalArgumentException.class, "invalid touch event", () -> new MotionEvent((int) wrong[0], wrong[1], wrong[2]));
        for (int[] wrong : new int[][] {{2, 1}, {-1, 1}, {0, -1}})
            Check.fails(IllegalArgumentException.class, "invalid key event", () -> new KeyEvent(wrong[0], wrong[1]));
    }

    static void thereIsNoXmlAndNoSensor() {
        Context context = TestApp.start();
        LayoutInflater inflater = LayoutInflater.from(context);
        Check.equal(context, inflater.getContext());
        Check.fails(UnsupportedOperationException.class, "XML", () -> inflater.inflate(1, null));
        OrientationEventListener listener = new OrientationEventListener(context) {
            @Override public void onOrientationChanged(int orientation) { throw new AssertionError(); }
        };
        listener.enable();
        listener.disable();
        Check.that(!listener.canDetectOrientation(), "it cannot turn");
    }
}
