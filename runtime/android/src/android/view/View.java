package android.view;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.AttributeSet;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/** A place in the window. Only the picture of a SurfaceView is ever shown. */
public class View implements KeyEvent.Callback {
    public static final int NO_ID = -1;
    public static final int VISIBLE = 0;
    public static final int INVISIBLE = 4;
    public static final int GONE = 8;

    /** How large a view may be, as one number: two bits for the kind, and the size. */
    public static class MeasureSpec {
        private static final int KIND = 3 << 30;
        public static final int UNSPECIFIED = 0;
        public static final int EXACTLY = 1 << 30;
        public static final int AT_MOST = 2 << 30;

        public static int makeMeasureSpec(int size, int mode) { return size & ~KIND | mode & KIND; }
        public static int getMode(int spec) { return spec & KIND; }
        public static int getSize(int spec) { return spec & ~KIND; }
    }

    public interface OnClickListener { void onClick(View view); }
    public interface OnLongClickListener { boolean onLongClick(View view); }
    public interface OnTouchListener { boolean onTouch(View view, MotionEvent event); }
    public interface OnKeyListener { boolean onKey(View view, int code, KeyEvent event); }
    public interface OnGenericMotionListener { boolean onGenericMotion(View view, MotionEvent event); }
    public interface OnHoverListener { boolean onHover(View view, MotionEvent event); }
    public interface OnFocusChangeListener { void onFocusChange(View view, boolean focused); }
    public interface OnSystemUiVisibilityChangeListener { void onSystemUiVisibilityChange(int visibility); }
    public interface OnApplyWindowInsetsListener { WindowInsets onApplyWindowInsets(View view, WindowInsets insets); }
    public interface OnAttachStateChangeListener {
        void onViewAttachedToWindow(View view);
        void onViewDetachedFromWindow(View view);
    }
    public interface OnLayoutChangeListener {
        void onLayoutChange(View view, int left, int top, int right, int bottom, int oldLeft, int oldTop, int oldRight, int oldBottom);
    }

    private final Context context;
    private final ViewTreeObserver alone = new ViewTreeObserver();
    private final List<OnAttachStateChangeListener> attachListeners = new ArrayList<>();
    private final List<OnLayoutChangeListener> layoutListeners = new ArrayList<>();
    private final Map<Integer, Object> tags = new HashMap<>();
    ViewGroup parent;
    /** The window that it is in, or null. */
    private Root root;
    private ViewGroup.LayoutParams params;
    private int left;
    private int top;
    private int width;
    private int height;
    private int measuredWidth;
    private int measuredHeight;
    private int id = NO_ID;
    private int visibility = VISIBLE;
    private int systemUiVisibility;
    private int minimumWidth;
    private int minimumHeight;
    private int paddingLeft;
    private int paddingTop;
    private int paddingRight;
    private int paddingBottom;
    private float alpha = 1f;
    private boolean enabled = true;
    private boolean clickable;
    private boolean focusable;
    private boolean focused;
    private boolean pressed;
    private boolean keepScreenOn;
    private CharSequence description;
    private Object tag;
    private OnClickListener click;
    private OnTouchListener touch;
    private OnKeyListener key;
    private OnGenericMotionListener motion;
    private OnHoverListener hover;
    private OnFocusChangeListener focus;
    private OnApplyWindowInsetsListener insetsListener;

    public View(Context context) {
        if (context == null) throw new IllegalArgumentException("a view requires a context");
        this.context = context;
    }
    public View(Context context, AttributeSet attributes) { this(context, attributes, 0, 0); }
    public View(Context context, AttributeSet attributes, int style) { this(context, attributes, style, 0); }
    public View(Context context, AttributeSet attributes, int style, int resource) {
        this(context);
        if (attributes == null) return;
        TypedArray xml = context.obtainStyledAttributes(attributes, ViewXml.VIEW);
        id = xml.getResourceId(ViewXml.ID, NO_ID);
        tag = xml.getText(ViewXml.TAG);
        description = xml.getText(ViewXml.DESCRIPTION);
        visibility = ViewXml.VISIBILITIES[xml.getInt(ViewXml.VISIBILITY, 0)];
        enabled = xml.getBoolean(ViewXml.ENABLED, true);
        clickable = xml.getBoolean(ViewXml.CLICKABLE, false);
        focusable = xml.getBoolean(ViewXml.FOCUSABLE, false) || xml.getBoolean(ViewXml.FOCUSABLE_IN_TOUCH_MODE, false);
        keepScreenOn = xml.getBoolean(ViewXml.KEEP_SCREEN_ON, false);
        alpha = xml.getFloat(ViewXml.ALPHA, 1);
        minimumWidth = xml.getDimensionPixelSize(ViewXml.MIN_WIDTH, 0);
        minimumHeight = xml.getDimensionPixelSize(ViewXml.MIN_HEIGHT, 0);
        int[] padding = ViewXml.sides(xml, ViewXml.PADDING);
        paddingLeft = padding[0];
        paddingTop = padding[1];
        paddingRight = padding[2];
        paddingBottom = padding[3];
        String method = xml.getString(ViewXml.ON_CLICK);
        if (method != null) {
            click = ViewXml.caller(method);
            clickable = true;
        }
        xml.recycle();
    }
    /** After it and all inside it were made from XML. */
    protected void onFinishInflate() { }

    public final Context getContext() { return context; }
    public Resources getResources() { return context.getResources(); }
    public final ViewParent getParent() { return parent; }
    public View getRootView() {
        View view = this;
        while (view.parent != null) view = view.parent;
        return view;
    }
    public Display getDisplay() { return root == null ? null : root.display; }
    public boolean isAttachedToWindow() { return root != null; }
    public IBinder getWindowToken() { return root == null ? null : root.token; }
    public IBinder getApplicationWindowToken() { return getWindowToken(); }
    public ViewTreeObserver getViewTreeObserver() { return root == null ? alone : root.observer; }

    // Where it is.
    public final int getLeft() { return left; }
    public final int getTop() { return top; }
    public final int getRight() { return left + width; }
    public final int getBottom() { return top + height; }
    public final int getWidth() { return width; }
    public final int getHeight() { return height; }
    public float getX() { return left; }
    public float getY() { return top; }
    public final int getMeasuredWidth() { return measuredWidth; }
    public final int getMeasuredHeight() { return measuredHeight; }
    public void getLocationInWindow(int[] out) {
        out[0] = out[1] = 0;
        for (View view = this; view != null; view = view.parent) {
            out[0] += view.left;
            out[1] += view.top;
        }
    }
    public void getLocationOnScreen(int[] out) { getLocationInWindow(out); }
    public final boolean getGlobalVisibleRect(Rect out) {
        int[] at = new int[2];
        getLocationInWindow(at);
        out.set(at[0], at[1], at[0] + width, at[1] + height);
        return width > 0 && height > 0 && isShown();
    }
    public void getWindowVisibleDisplayFrame(Rect out) {
        out.set(0, 0, getResources().getDisplayMetrics().widthPixels, getResources().getDisplayMetrics().heightPixels);
    }
    public void getHitRect(Rect out) { out.set(left, top, left + width, top + height); }
    public void getDrawingRect(Rect out) { out.set(0, 0, width, height); }

    // What the app says about it.
    public void setId(int value) { id = value; }
    public int getId() { return id; }
    public final <T extends View> T findViewById(int wanted) { return wanted == NO_ID ? null : find(wanted); }
    @SuppressWarnings("unchecked") // As in Android, the app says which view it means.
    <T extends View> T find(int wanted) { return id == wanted ? (T) this : null; }
    @SuppressWarnings("unchecked")
    public final <T extends View> T findViewWithTag(Object wanted) { return wanted == null ? null : (T) tagged(wanted); }
    View tagged(Object wanted) { return wanted.equals(tag) ? this : null; }
    public void setTag(Object value) { tag = value; }
    public Object getTag() { return tag; }
    public void setTag(int name, Object value) { tags.put(name, value); }
    public Object getTag(int name) { return tags.get(name); }
    public void setSystemUiVisibility(int flags) { systemUiVisibility = flags; }
    public int getSystemUiVisibility() { return systemUiVisibility; }
    public void setContentDescription(CharSequence value) { description = value; }
    public CharSequence getContentDescription() { return description; }
    public void setBackgroundColor(int color) { }
    public void setAlpha(float value) { alpha = value; }
    public float getAlpha() { return alpha; }
    public void setEnabled(boolean value) { enabled = value; }
    public boolean isEnabled() { return enabled; }
    public void setPressed(boolean value) { pressed = value; }
    public boolean isPressed() { return pressed; }
    public void setKeepScreenOn(boolean value) { keepScreenOn = value; }
    public boolean getKeepScreenOn() { return keepScreenOn; }
    public void setPadding(int fromLeft, int fromTop, int fromRight, int fromBottom) {
        paddingLeft = fromLeft;
        paddingTop = fromTop;
        paddingRight = fromRight;
        paddingBottom = fromBottom;
        requestLayout();
    }
    public int getPaddingLeft() { return paddingLeft; }
    public int getPaddingTop() { return paddingTop; }
    public int getPaddingRight() { return paddingRight; }
    public int getPaddingBottom() { return paddingBottom; }
    public void setMinimumWidth(int value) {
        minimumWidth = value;
        requestLayout();
    }
    public void setMinimumHeight(int value) {
        minimumHeight = value;
        requestLayout();
    }
    public int getMinimumWidth() { return minimumWidth; }
    public int getMinimumHeight() { return minimumHeight; }

    public void setVisibility(int value) {
        if (visibility == value) return;
        visibility = value;
        requestLayout();
    }
    public int getVisibility() { return visibility; }
    public boolean isShown() {
        for (View view = this; view != null; view = view.parent) if (view.visibility != VISIBLE) return false;
        return root != null;
    }
    public int getWindowVisibility() { return root == null ? GONE : VISIBLE; }

    // Who hears of what.
    public void setOnClickListener(OnClickListener listener) {
        click = listener;
        clickable = true;
    }
    public boolean hasOnClickListeners() { return click != null; }
    public void setOnTouchListener(OnTouchListener listener) { touch = listener; }
    public void setOnKeyListener(OnKeyListener listener) { key = listener; }
    public void setOnGenericMotionListener(OnGenericMotionListener listener) { motion = listener; }
    public void setOnFocusChangeListener(OnFocusChangeListener listener) { focus = listener; }
    public OnFocusChangeListener getOnFocusChangeListener() { return focus; }
    /** Never called, as Android has no bars here that come and go. */
    public void setOnSystemUiVisibilityChangeListener(OnSystemUiVisibilityChangeListener listener) { }
    public void addOnAttachStateChangeListener(OnAttachStateChangeListener listener) { attachListeners.add(listener); }
    public void removeOnAttachStateChangeListener(OnAttachStateChangeListener listener) { attachListeners.remove(listener); }
    public void addOnLayoutChangeListener(OnLayoutChangeListener listener) { layoutListeners.add(listener); }
    public void removeOnLayoutChangeListener(OnLayoutChangeListener listener) { layoutListeners.remove(listener); }

    public void setClickable(boolean value) { clickable = value; }
    public boolean isClickable() { return clickable; }
    public boolean performClick() {
        if (click == null) return false;
        click.onClick(this);
        return true;
    }
    public boolean callOnClick() { return performClick(); }
    public boolean dispatchTouchEvent(MotionEvent event) {
        return touch != null && enabled && touch.onTouch(this, event) || onTouchEvent(event);
    }
    public boolean onTouchEvent(MotionEvent event) {
        if (!clickable) return false;
        boolean inside = event.getX() >= 0 && event.getY() >= 0 && event.getX() < getWidth() && event.getY() < getHeight();
        if (enabled && inside && event.getActionMasked() == MotionEvent.ACTION_UP) performClick();
        return true;
    }
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_HOVER_MOVE && dispatchHoverEvent(event)) return true;
        return motion != null && enabled && motion.onGenericMotion(this, event) || onGenericMotionEvent(event);
    }
    protected boolean dispatchHoverEvent(MotionEvent event) { return hover != null && enabled && hover.onHover(this, event) || onHoverEvent(event); }
    public boolean onHoverEvent(MotionEvent event) { return false; }
    public void setOnHoverListener(OnHoverListener listener) { hover = listener; }
    public boolean onGenericMotionEvent(MotionEvent event) { return false; }
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (key != null && enabled && key.onKey(this, event.getKeyCode(), event)) return true;
        return event.dispatch(this);
    }
    @Override public boolean onKeyDown(int code, KeyEvent event) { return false; }
    @Override public boolean onKeyUp(int code, KeyEvent event) { return false; }

    public void setFocusable(boolean value) { focusable = value; }
    public void setFocusableInTouchMode(boolean value) { if (value) focusable = true; }
    public final boolean isFocusable() { return focusable; }
    public final boolean requestFocus() { return requestFocus(0); }
    public final boolean requestFocus(int direction) { return requestFocus(direction, null); }
    public boolean requestFocus(int direction, Rect from) {
        if (!focusable) return false;
        View before = getRootView().findFocus();
        if (before != null && before != this) before.setFocused(false);
        setFocused(true);
        return true;
    }
    public void clearFocus() { setFocused(false); }
    private void setFocused(boolean value) {
        if (focused == value) return;
        focused = value;
        onFocusChanged(value, 0, null);
    }
    protected void onFocusChanged(boolean gained, int direction, Rect from) { if (focus != null) focus.onFocusChange(this, gained); }
    public boolean hasFocus() { return focused; }
    public boolean isFocused() { return focused; }
    public View findFocus() { return focused ? this : null; }
    public boolean hasWindowFocus() { return root != null && root.focused; }
    public void onWindowFocusChanged(boolean value) { }
    public void dispatchWindowFocusChanged(boolean value) { onWindowFocusChanged(value); }

    // Work for later.
    public Handler getHandler() { return root == null ? null : new Handler(Looper.getMainLooper()); }
    public boolean post(Runnable work) { return new Handler(Looper.getMainLooper()).post(work); }
    public boolean postDelayed(Runnable work, long millis) { return new Handler(Looper.getMainLooper()).postDelayed(work, millis); }
    public boolean removeCallbacks(Runnable work) {
        new Handler(Looper.getMainLooper()).removeCallbacks(work);
        return true;
    }

    protected void onDraw(Canvas target) { }
    protected void dispatchDraw(Canvas target) { }
    public void draw(Canvas target) {
        onDraw(target);
        dispatchDraw(target);
    }
    // Nothing is drawn, so nothing has to be drawn again.
    public void invalidate() { }
    public void postInvalidate() { }

    // What Android leaves free at the edges, which is nothing here.
    public WindowInsets getRootWindowInsets() { return root == null ? null : new WindowInsets(); }
    public void setOnApplyWindowInsetsListener(OnApplyWindowInsetsListener listener) { insetsListener = listener; }
    public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
        return insetsListener != null ? insetsListener.onApplyWindowInsets(this, insets) : onApplyWindowInsets(insets);
    }
    public WindowInsets onApplyWindowInsets(WindowInsets insets) { return insets; }
    public void requestApplyInsets() {
        if (root != null) post(() -> { if (root != null) getRootView().dispatchApplyWindowInsets(new WindowInsets()); });
    }

    // How large it is, which it says itself, and its parent then decides.
    public ViewGroup.LayoutParams getLayoutParams() { return params; }
    public void setLayoutParams(ViewGroup.LayoutParams value) {
        params = Objects.requireNonNull(value, "params");
        requestLayout();
    }
    public void requestLayout() { if (root != null) root.layOut(); }
    public boolean isLayoutRequested() { return root != null && root.waiting; }
    public boolean isInLayout() { return root != null && root.busy; }
    public void forceLayout() { }

    public final void measure(int widthSpec, int heightSpec) { onMeasure(widthSpec, heightSpec); }
    protected void onMeasure(int widthSpec, int heightSpec) {
        setMeasuredDimension(getDefaultSize(getSuggestedMinimumWidth(), widthSpec), getDefaultSize(getSuggestedMinimumHeight(), heightSpec));
    }
    protected final void setMeasuredDimension(int newWidth, int newHeight) {
        measuredWidth = newWidth;
        measuredHeight = newHeight;
    }
    protected int getSuggestedMinimumWidth() { return minimumWidth; }
    protected int getSuggestedMinimumHeight() { return minimumHeight; }
    public static int getDefaultSize(int size, int spec) {
        return MeasureSpec.getMode(spec) == MeasureSpec.UNSPECIFIED ? size : MeasureSpec.getSize(spec);
    }
    public static int resolveSize(int size, int spec) {
        switch (MeasureSpec.getMode(spec)) {
            case MeasureSpec.EXACTLY: return MeasureSpec.getSize(spec);
            case MeasureSpec.AT_MOST: return Math.min(size, MeasureSpec.getSize(spec));
            default: return size;
        }
    }

    public void layout(int newLeft, int newTop, int newRight, int newBottom) {
        int oldLeft = left, oldTop = top, oldWidth = width, oldHeight = height;
        left = newLeft;
        top = newTop;
        width = newRight - newLeft;
        height = newBottom - newTop;
        boolean resized = width != oldWidth || height != oldHeight;
        boolean changed = resized || left != oldLeft || top != oldTop;
        if (resized) onSizeChanged(width, height, oldWidth, oldHeight);
        onLayout(changed, left, top, newRight, newBottom);
        if (changed) for (OnLayoutChangeListener each : new ArrayList<>(layoutListeners))
            each.onLayoutChange(this, left, top, newRight, newBottom, oldLeft, oldTop, oldLeft + oldWidth, oldTop + oldHeight);
    }
    protected void onLayout(boolean changed, int newLeft, int newTop, int newRight, int newBottom) { }
    protected void onSizeChanged(int newWidth, int newHeight, int oldWidth, int oldHeight) { }

    protected void onAttachedToWindow() { }
    protected void onDetachedFromWindow() { }

    void attach(Root window) {
        root = window;
        alone.ddbMoveTo(window.observer);
        onAttachedToWindow();
        for (OnAttachStateChangeListener each : new ArrayList<>(attachListeners)) each.onViewAttachedToWindow(this);
    }
    void detach() {
        if (root == null) return;
        try {
            disconnect();
            onDetachedFromWindow();
            for (OnAttachStateChangeListener each : new ArrayList<>(attachListeners)) each.onViewDetachedFromWindow(this);
        } finally {
            root = null;
            width = height = 0;
        }
    }
    final Root root() { return root; }

    /** All views are where they belong now. */
    void placed() { }
    /** The view is about to leave the window. */
    void disconnect() { }
}
