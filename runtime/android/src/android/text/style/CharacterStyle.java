package android.text.style;

import android.text.TextPaint;

/** What part of a text looks like. */
public abstract class CharacterStyle {
    public abstract void updateDrawState(TextPaint paint);
    public CharacterStyle getUnderlying() { return this; }
}
