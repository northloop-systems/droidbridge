package android.widget;

import android.content.Context;
import android.text.Editable;
import android.text.Selection;
import android.text.Spannable;
import android.util.AttributeSet;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** A text that the user writes, with the keyboard. The app has to show it, as views are not drawn. */
public class EditText extends TextView {
    public EditText(Context context) { this(context, null); }
    public EditText(Context context, AttributeSet attributes) { this(context, attributes, 0, 0); }
    public EditText(Context context, AttributeSet attributes, int style) { this(context, attributes, style, 0); }
    @SuppressWarnings("this-escape") // As in Android, it is set up here.
    public EditText(Context context, AttributeSet attributes, int style, int resource) {
        super(context, attributes, style, resource);
        setFocusable(true);
        setClickable(true);
        if (!(super.getText() instanceof Editable)) setText(super.getText(), BufferType.EDITABLE);
    }

    /** Also while the class above is still being made, which already sets a text. */
    @Override public Editable getText() {
        CharSequence text = super.getText();
        if (text instanceof Editable) return (Editable) text;
        super.setText(text, BufferType.EDITABLE);
        return (Editable) super.getText();
    }
    @Override public void setText(CharSequence value, BufferType kind) { super.setText(value, BufferType.EDITABLE); }
    @Override protected boolean getDefaultEditable() { return true; }

    public void setSelection(int start, int stop) { Selection.setSelection(getText(), start, stop); }
    public void setSelection(int at) { Selection.setSelection(getText(), at); }
    public void selectAll() { Selection.selectAll(getText()); }
    public void extendSelection(int to) { Selection.extendSelection(getText(), to); }

    @Override public boolean onTouchEvent(MotionEvent event) {
        if (isEnabled() && event.getActionMasked() == MotionEvent.ACTION_UP) requestFocus();
        return super.onTouchEvent(event);
    }

    @Override public boolean onKeyDown(int code, KeyEvent event) {
        if (!isEnabled()) return super.onKeyDown(code, event);
        if (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER) {
            if (!ddbEntered(event) && !isSingleLine()) write("\n");
            return true;
        }
        if (event.isCtrlPressed() && !event.isAltPressed()) {
            if (code != KeyEvent.KEYCODE_A) return super.onKeyDown(code, event);
            selectAll();
            return true;
        }
        if (edit(code, event)) return true;
        int typed = event.getUnicodeChar();
        if (typed < ' ' || typed == 0x7f || !Character.isValidCodePoint(typed)) return super.onKeyDown(code, event);
        write(new String(Character.toChars(typed)));
        return true;
    }

    /** Puts it where the cursor is, or in place of what is selected. */
    private void write(CharSequence added) {
        Editable text = getText();
        int from = from(text), to = to(text), before = text.length();
        text.replace(from, to, added);
        // A filter may have let less of it in, and who heard of it may have changed all.
        int at = to + text.length() - before;
        Selection.setSelection(text, Math.max(0, Math.min(text.length(), at)));
    }
    /** An app may have put a text without a selection here. */
    private static int from(Spannable text) { return Math.max(0, Math.min(Selection.getSelectionStart(text), Selection.getSelectionEnd(text))); }
    private static int to(Spannable text) { return Math.max(0, Math.max(Selection.getSelectionStart(text), Selection.getSelectionEnd(text))); }

    private boolean edit(int code, KeyEvent event) {
        Editable text = getText();
        int from = from(text), to = to(text), cursor = Math.max(0, Selection.getSelectionEnd(text));
        boolean selected = from != to, more = event.isShiftPressed();
        switch (code) {
            case KeyEvent.KEYCODE_DEL:
                if (!selected && from > 0) setSelection(before(text, from), from);
                write("");
                return true;
            case KeyEvent.KEYCODE_FORWARD_DEL:
                if (!selected && to < text.length()) setSelection(to, after(text, to));
                write("");
                return true;
            case KeyEvent.KEYCODE_DPAD_LEFT: return go(selected && !more ? from : cursor > 0 ? before(text, cursor) : 0, more);
            case KeyEvent.KEYCODE_DPAD_RIGHT: return go(selected && !more ? to : cursor < text.length() ? after(text, cursor) : cursor, more);
            case KeyEvent.KEYCODE_MOVE_HOME: return go(0, more);
            case KeyEvent.KEYCODE_MOVE_END: return go(text.length(), more);
            default: return false;
        }
    }
    private boolean go(int to, boolean more) {
        if (more) extendSelection(to);
        else setSelection(to);
        return true;
    }
    /** An emoji is two characters. */
    private static int before(CharSequence text, int at) { return Character.offsetByCodePoints(text, at, -1); }
    private static int after(CharSequence text, int at) { return Character.offsetByCodePoints(text, at, 1); }
}
