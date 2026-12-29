package android.text.style;

import android.text.TextPaint;

/** What part of a text looks like, where that changes its size. */
public abstract class MetricAffectingSpan extends CharacterStyle {
    public abstract void updateMeasureState(TextPaint paint);
    @Override public MetricAffectingSpan getUnderlying() { return this; }
}
