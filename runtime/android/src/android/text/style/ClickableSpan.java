package android.text.style;

import android.text.TextPaint;
import android.view.View;

/** Text that does something when it is pressed. */
public abstract class ClickableSpan extends CharacterStyle {
    public abstract void onClick(View view);
    @Override public void updateDrawState(TextPaint paint) { }
}
