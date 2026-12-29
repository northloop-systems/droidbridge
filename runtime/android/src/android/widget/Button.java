package android.widget;

import android.content.Context;
import android.util.AttributeSet;

/** A text to press. */
public class Button extends TextView {
    @SuppressWarnings("this-escape") // It only sets its own state.
    public Button(Context context) { super(context); setClickable(true); }
    @SuppressWarnings("this-escape")
    public Button(Context context, AttributeSet attributes) { super(context, attributes); setClickable(true); }
    @SuppressWarnings("this-escape")
    public Button(Context context, AttributeSet attributes, int style) { super(context, attributes, style); setClickable(true); }
    @SuppressWarnings("this-escape")
    public Button(Context context, AttributeSet attributes, int style, int resource) { super(context, attributes, style, resource); setClickable(true); }
}
