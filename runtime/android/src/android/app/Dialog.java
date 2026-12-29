package android.app;

import android.content.Context;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.Spanned;
import android.text.style.URLSpan;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.widget.TextView;
import ddb.runtime.MainThread;
import ddb.runtime.Questions;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * A window over the Activity. The desktop shows it, with its texts and what can be pressed as
 * buttons, but not what the app wants it to look like.
 */
public class Dialog implements DialogInterface, Window.Callback {
    private final Context context;
    private final Window window;
    private CharSequence title;
    private OnCancelListener cancelled;
    private OnDismissListener dismissed;
    private OnShowListener shown;
    private OnKeyListener key;
    private Activity owner;
    private boolean created;
    private boolean showing;
    private boolean cancelable = true;
    private int question;

    @SuppressWarnings("this-escape") // The window only keeps it, and asks nothing yet.
    public Dialog(Context context) {
        this.context = Objects.requireNonNull(context, "context");
        window = Window.ddbFor(context, this);
    }
    public Dialog(Context context, int theme) { this(context); }
    protected Dialog(Context context, boolean cancelable, OnCancelListener listener) {
        this(context);
        this.cancelable = cancelable;
        cancelled = listener;
    }

    public final Context getContext() { return context; }
    public Window getWindow() { return window; }
    public LayoutInflater getLayoutInflater() { return window.getLayoutInflater(); }
    public final boolean requestWindowFeature(int feature) { return window.requestFeature(feature); }
    public void setContentView(View view) { window.setContentView(view); }
    public void setContentView(View view, ViewGroup.LayoutParams params) { window.setContentView(view, params); }
    public void addContentView(View view, ViewGroup.LayoutParams params) { window.addContentView(view, params); }
    public <T extends View> T findViewById(int id) { return window.findViewById(id); }
    public View getCurrentFocus() { return window.getCurrentFocus(); }
    public void setTitle(CharSequence value) { title = value; }
    public void setTitle(int id) { setTitle(context.getText(id)); }
    public void setOnCancelListener(OnCancelListener listener) { cancelled = listener; }
    public void setOnDismissListener(OnDismissListener listener) { dismissed = listener; }
    public void setOnShowListener(OnShowListener listener) { shown = listener; }
    public void setOnKeyListener(OnKeyListener listener) { key = listener; }
    public final void setOwnerActivity(Activity value) { owner = value; }
    public final Activity getOwnerActivity() { return owner; }
    public void setCancelable(boolean value) { cancelable = value; }
    /** Nobody can press beside it. */
    public void setCanceledOnTouchOutside(boolean value) { }
    public boolean isShowing() { return showing; }

    protected void onCreate(Bundle state) { }
    protected void onStart() { }
    protected void onStop() { }
    public void create() {
        if (created) return;
        created = true;
        onCreate(null);
    }

    public void show() {
        if (showing) return;
        create();
        onStart();
        showing = true;
        ask();
        if (shown != null) shown.onShow(this);
    }

    /** Have it shown on the desktop. */
    private void ask() {
        List<String> pieces = new ArrayList<>(), labels = new ArrayList<>();
        List<View> buttons = new ArrayList<>();
        ddbRead(pieces, buttons);
        for (View each : buttons) labels.add(((TextView) each).getText().toString());
        String name = title == null ? "" : title.toString();
        System.err.println("DDB the app shows a dialog: " + name + " " + pieces + " " + labels);
        if (!MainThread.hasLoop()) return;
        Handler here = new Handler(Looper.myLooper() == null ? Looper.getMainLooper() : Looper.myLooper());
        question = Questions.own().ask(name, labels, pieces, pressed -> here.post(() -> answered(pressed < 0 ? null : buttons.get(pressed))));
    }
    void ddbRead(List<String> pieces, List<View> buttons) { read(window.getDecorView(), pieces, buttons); }
    /** What can be pressed becomes a button, and the other text pieces of text and links in turns. */
    private static void read(View view, List<String> pieces, List<View> buttons) {
        if (view.getVisibility() != View.VISIBLE) return;
        if (view instanceof TextView && ((TextView) view).getText().length() != 0) {
            if (view.isClickable()) buttons.add(view);
            else read(((TextView) view).getText(), pieces);
        }
        if (view instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) view).getChildCount(); i++) read(((ViewGroup) view).getChildAt(i), pieces, buttons);
    }
    private static void read(CharSequence text, List<String> pieces) {
        int at = 0;
        if (text instanceof Spanned) {
            Spanned marked = (Spanned) text;
            for (int next; at < text.length(); at = next) {
                next = marked.nextSpanTransition(at, text.length(), URLSpan.class);
                URLSpan[] links = marked.getSpans(at, next, URLSpan.class);
                pieces.add(text.subSequence(at, next).toString());
                pieces.add(links.length == 0 || links[0].getURL() == null ? "" : links[0].getURL());
            }
        } else {
            pieces.add(text.toString());
            pieces.add("");
        }
        pieces.add("\n");
        pieces.add("");
    }
    /** A button was pressed, or with null the window closed. */
    private void answered(View pressed) {
        if (!showing) return;
        if (pressed != null) pressed.performClick();
        else if (cancelable) onBackPressed();
        // It may only have changed.
        if (showing) ask();
    }
    public void hide() { }
    @Override public void cancel() {
        if (showing && cancelled != null) cancelled.onCancel(this);
        dismiss();
    }
    @Override public void dismiss() {
        if (!showing) return;
        showing = false;
        if (question != 0) Questions.own().withdraw(question);
        onStop();
        if (dismissed != null) dismissed.onDismiss(this);
    }

    public void onBackPressed() { cancel(); }
    public boolean onTouchEvent(MotionEvent event) { return false; }
    public boolean onGenericMotionEvent(MotionEvent event) { return false; }
    public boolean onKeyDown(int code, KeyEvent event) { return false; }
    public boolean onKeyUp(int code, KeyEvent event) { return false; }
    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (key != null && key.onKey(this, event.getKeyCode(), event) || window.getDecorView().dispatchKeyEvent(event)) return true;
        return event.getAction() == KeyEvent.ACTION_DOWN ? onKeyDown(event.getKeyCode(), event) : onKeyUp(event.getKeyCode(), event);
    }
    @Override public boolean dispatchTouchEvent(MotionEvent event) { return window.getDecorView().dispatchTouchEvent(event) || onTouchEvent(event); }
    @Override public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return window.getDecorView().dispatchGenericMotionEvent(event) || onGenericMotionEvent(event);
    }
    @Override public void onContentChanged() { }
    @Override public void onWindowFocusChanged(boolean focused) { }
    @Override public void onAttachedToWindow() { }
    @Override public void onDetachedFromWindow() { }
    @Override public void onWindowAttributesChanged(WindowManager.LayoutParams attributes) { }
}
