package android.text.style;

import android.text.TextPaint;

/** Bold, 1, or italic, 2, or both. */
public class StyleSpan extends MetricAffectingSpan {
    private final int style;

    public StyleSpan(int style) { this.style = style; }
    public int getStyle() { return style; }
    @Override public void updateDrawState(TextPaint paint) { }
    @Override public void updateMeasureState(TextPaint paint) { }
}
