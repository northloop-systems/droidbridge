package android.view;

import java.util.ArrayList;
import java.util.List;

/** Tells about all views of a window together. */
public final class ViewTreeObserver {
    public interface OnGlobalLayoutListener { void onGlobalLayout(); }
    public interface OnPreDrawListener { boolean onPreDraw(); }
    public interface OnDrawListener { void onDraw(); }
    public interface OnWindowFocusChangeListener { void onWindowFocusChanged(boolean focused); }

    private final List<OnGlobalLayoutListener> layout = new ArrayList<>();
    private final List<OnPreDrawListener> before = new ArrayList<>();
    private final List<OnDrawListener> draw = new ArrayList<>();
    private final List<OnWindowFocusChangeListener> focus = new ArrayList<>();

    ViewTreeObserver() { }

    public boolean isAlive() { return true; }

    public void addOnGlobalLayoutListener(OnGlobalLayoutListener listener) { layout.add(listener); }
    public void removeOnGlobalLayoutListener(OnGlobalLayoutListener listener) { layout.remove(listener); }
    public void removeGlobalOnLayoutListener(OnGlobalLayoutListener listener) { layout.remove(listener); }
    public void addOnPreDrawListener(OnPreDrawListener listener) { before.add(listener); }
    public void removeOnPreDrawListener(OnPreDrawListener listener) { before.remove(listener); }
    public void addOnDrawListener(OnDrawListener listener) { draw.add(listener); }
    public void removeOnDrawListener(OnDrawListener listener) { draw.remove(listener); }
    public void addOnWindowFocusChangeListener(OnWindowFocusChangeListener listener) { focus.add(listener); }
    public void removeOnWindowFocusChangeListener(OnWindowFocusChangeListener listener) { focus.remove(listener); }

    public void dispatchOnGlobalLayout() { for (OnGlobalLayoutListener each : new ArrayList<>(layout)) each.onGlobalLayout(); }
    /** True if somebody would rather wait with drawing. */
    public boolean dispatchOnPreDraw() {
        boolean wait = false;
        for (OnPreDrawListener each : new ArrayList<>(before)) wait |= !each.onPreDraw();
        for (OnDrawListener each : new ArrayList<>(draw)) each.onDraw();
        return wait;
    }
    void focus(boolean focused) { for (OnWindowFocusChangeListener each : new ArrayList<>(focus)) each.onWindowFocusChanged(focused); }

    /** Those who asked a view before it was in a window. */
    void ddbMoveTo(ViewTreeObserver window) {
        window.layout.addAll(layout);
        window.before.addAll(before);
        window.draw.addAll(draw);
        window.focus.addAll(focus);
        layout.clear();
        before.clear();
        draw.clear();
        focus.clear();
    }
}
