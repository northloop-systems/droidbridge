package android.graphics.drawable;

import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Canvas;

/** A picture. */
public class BitmapDrawable extends Drawable {
    private static final int TRANSLUCENT = -3;
    private final Bitmap bitmap;

    public BitmapDrawable(Resources resources, Bitmap bitmap) { this.bitmap = bitmap; }
    public final Bitmap getBitmap() { return bitmap; }
    @Override public int getIntrinsicWidth() { return bitmap == null ? -1 : bitmap.getWidth(); }
    @Override public int getIntrinsicHeight() { return bitmap == null ? -1 : bitmap.getHeight(); }
    @Override public void draw(Canvas canvas) { }
    @Override public void setAlpha(int alpha) { }
    @Override public int getOpacity() { return TRANSLUCENT; }
}
