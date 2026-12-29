package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;

/** Keeps its text. What it looks like is not kept, as it is not drawn. */
public class TextView extends View {
    public enum BufferType { NORMAL, SPANNABLE, EDITABLE }

    private CharSequence text = "";
    private CharSequence hint;

    public TextView(Context context) { super(context); }
    public TextView(Context context, AttributeSet attributes) { this(context, attributes, 0, 0); }
    public TextView(Context context, AttributeSet attributes, int style) { this(context, attributes, style, 0); }
    @SuppressWarnings("this-escape") // As in Android, a view that wants to know its text is told of this one too.
    public TextView(Context context, AttributeSet attributes, int style, int resource) {
        super(context, attributes, style, resource);
        if (attributes == null) return;
        TypedArray xml = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.hint, android.R.attr.text});
        hint = xml.getText(0);
        setText(xml.getText(1), BufferType.NORMAL);
        xml.recycle();
    }

    public CharSequence getText() { return text; }
    public final void setText(CharSequence value) { setText(value, BufferType.NORMAL); }
    public void setText(CharSequence value, BufferType kind) { text = value == null ? "" : value; }
    public final void setText(int id) { setText(getResources().getText(id)); }
    public int length() { return text.length(); }
    public CharSequence getHint() { return hint; }
    public final void setHint(CharSequence value) { hint = value; }
    public final void setHint(int id) throws Resources.NotFoundException { setHint(getResources().getText(id)); }
}
