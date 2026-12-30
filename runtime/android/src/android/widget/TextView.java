package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.text.Editable;
import android.text.InputFilter;
import android.text.Selection;
import android.text.Spanned;
import android.text.SpannedString;
import android.text.TextWatcher;
import android.util.AttributeSet;
import android.view.KeyEvent;
import android.view.View;
import java.util.ArrayList;
import java.util.List;

/** Keeps its text. What it looks like is not kept, as it is not drawn. */
public class TextView extends View {
    public enum BufferType { NORMAL, SPANNABLE, EDITABLE }

    public interface OnEditorActionListener { boolean onEditorAction(TextView view, int action, KeyEvent event); }

    private static final Spanned EMPTY = new SpannedString("");
    private static final int CLASS_MASK = 0xf, CLASS_TEXT = 1, MULTI_LINE = 0x20000;

    /** Tells the listeners of what changes in a text that can be edited. */
    private final class Changes implements TextWatcher {
        @Override public void beforeTextChanged(CharSequence now, int start, int count, int after) { before(now, start, count, after); }
        @Override public void onTextChanged(CharSequence now, int start, int before, int count) { changed(now, start, before, count); }
        @Override public void afterTextChanged(Editable now) { after(now); }
    }

    private CharSequence text = "";
    /** Null while the class above is still being made. */
    private List<TextWatcher> watchers;
    private Changes changes;
    private InputFilter[] filters = {};
    private OnEditorActionListener editor;
    private int inputType;
    private int options;
    private boolean singleLine;
    private CharSequence hint;

    public TextView(Context context) { super(context); }
    public TextView(Context context, AttributeSet attributes) { this(context, attributes, 0, 0); }
    public TextView(Context context, AttributeSet attributes, int style) { this(context, attributes, style, 0); }
    @SuppressWarnings("this-escape") // As in Android, a view that wants to know its text is told of this one too.
    public TextView(Context context, AttributeSet attributes, int style, int resource) {
        super(context, attributes, style, resource);
        if (attributes == null) return;
        TypedArray xml = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.hint, android.R.attr.text, android.R.attr.singleLine, android.R.attr.inputType, android.R.attr.imeOptions});
        hint = xml.getText(0);
        setText(xml.getText(1), BufferType.NORMAL);
        if (xml.hasValue(3)) setInputType(xml.getInt(3, 0));
        if (xml.getBoolean(2, false)) setSingleLine();
        options = xml.getInt(4, 0);
        xml.recycle();
    }

    public CharSequence getText() { return text; }
    public final void setText(CharSequence value) { setText(value, BufferType.NORMAL); }
    public void setText(CharSequence value, BufferType kind) {
        CharSequence next = value == null ? "" : value;
        for (InputFilter each : filters) {
            CharSequence other = each.filter(next, 0, next.length(), EMPTY, 0, 0);
            if (other != null) next = other;
        }
        int gone = text.length();
        before(text, 0, gone, next.length());
        if (text instanceof Editable) ((Editable) text).removeSpan(changes);
        if (kind == BufferType.EDITABLE) {
            Editable made = Editable.Factory.getInstance().newEditable(next);
            made.setFilters(filters);
            Selection.setSelection(made, 0);
            if (changes == null) changes = new Changes();
            made.setSpan(changes, 0, made.length(), Spanned.SPAN_INCLUSIVE_INCLUSIVE);
            next = made;
        }
        text = next;
        changed(text, 0, gone, text.length());
        if (text instanceof Editable) after((Editable) text);
        else if (watchers != null && !watchers.isEmpty()) after(Editable.Factory.getInstance().newEditable(text));
    }
    protected boolean getDefaultEditable() { return false; }
    public void append(CharSequence added, int start, int end) {
        if (!(text instanceof Editable)) setText(text, BufferType.EDITABLE);
        ((Editable) text).append(added, start, end);
    }
    public final void append(CharSequence added) { append(added, 0, added.length()); }

    public void addTextChangedListener(TextWatcher listener) {
        if (watchers == null) watchers = new ArrayList<>();
        watchers.add(listener);
    }
    public void removeTextChangedListener(TextWatcher listener) { if (watchers != null) watchers.remove(listener); }
    private List<TextWatcher> listening() { return watchers == null ? new ArrayList<>() : new ArrayList<>(watchers); }
    private void before(CharSequence now, int start, int count, int after) { for (TextWatcher each : listening()) each.beforeTextChanged(now, start, count, after); }
    private void changed(CharSequence now, int start, int before, int count) {
        onTextChanged(now, start, before, count);
        for (TextWatcher each : listening()) each.onTextChanged(now, start, before, count);
    }
    private void after(Editable now) { for (TextWatcher each : listening()) each.afterTextChanged(now); }
    protected void onTextChanged(CharSequence now, int start, int before, int count) { }

    public int getSelectionStart() { return Selection.getSelectionStart(getText()); }
    public int getSelectionEnd() { return Selection.getSelectionEnd(getText()); }
    public boolean hasSelection() { return getSelectionStart() >= 0 && getSelectionStart() != getSelectionEnd(); }

    public void setFilters(InputFilter[] value) {
        filters = value.clone();
        if (text instanceof Editable) ((Editable) text).setFilters(filters);
    }
    public InputFilter[] getFilters() { return filters.clone(); }
    public void setInputType(int type) {
        inputType = type;
        singleLine = (type & CLASS_MASK) != 0 && !((type & CLASS_MASK) == CLASS_TEXT && (type & MULTI_LINE) != 0);
    }
    public void setRawInputType(int type) { inputType = type; }
    public int getInputType() { return inputType; }
    public void setImeOptions(int value) { options = value; }
    public int getImeOptions() { return options; }
    public void setSingleLine() { setSingleLine(true); }
    public void setSingleLine(boolean value) { singleLine = value; }
    public boolean isSingleLine() { return singleLine; }

    public void setOnEditorActionListener(OnEditorActionListener listener) { editor = listener; }
    public void onEditorAction(int action) { if (editor != null) editor.onEditorAction(this, action, null); }
    /** The user pressed enter, and it says if the app took it. */
    final boolean ddbEntered(KeyEvent event) { return editor != null && editor.onEditorAction(this, 0, event); }
    public final void setText(int id) { setText(getResources().getText(id)); }
    public int length() { return text.length(); }
    public CharSequence getHint() { return hint; }
    public final void setHint(CharSequence value) { hint = value; }
    public final void setHint(int id) throws Resources.NotFoundException { setHint(getResources().getText(id)); }
}
