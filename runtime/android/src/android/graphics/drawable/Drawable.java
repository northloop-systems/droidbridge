package android.graphics.drawable;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Rect;
import java.io.InputStream;

/** Something that a view shows. It has a size and a place, but is not drawn. */
public abstract class Drawable {
    private Rect bounds = new Rect();
    private Callback callback;
    private int level;
    private int[] state = {};

    public interface Callback {
        void invalidateDrawable(Drawable who);
        void scheduleDrawable(Drawable who, Runnable what, long when);
        void unscheduleDrawable(Drawable who, Runnable what);
    }

    public abstract void draw(Canvas canvas);
    public abstract void setAlpha(int alpha);
    public abstract int getOpacity();

    public void setBounds(int left, int top, int right, int bottom) { bounds = new Rect(left, top, right, bottom); }
    public void setBounds(Rect value) { setBounds(value.left, value.top, value.right, value.bottom); }
    public final Rect getBounds() { return bounds; }
    public int getIntrinsicWidth() { return -1; }
    public int getIntrinsicHeight() { return -1; }
    public int getMinimumWidth() { return Math.max(0, getIntrinsicWidth()); }
    public int getMinimumHeight() { return Math.max(0, getIntrinsicHeight()); }
    public final void setCallback(Callback value) { callback = value; }
    public Callback getCallback() { return callback; }
    public void invalidateSelf() { if (callback != null) callback.invalidateDrawable(this); }
    public final boolean setLevel(int value) {
        boolean changed = level != value;
        level = value;
        return changed;
    }
    public final int getLevel() { return level; }
    public boolean setState(int[] value) {
        state = value.clone();
        return false;
    }
    public int[] getState() { return state.clone(); }
    public boolean isStateful() { return false; }
    public Drawable mutate() { return this; }

    public static Drawable createFromStream(InputStream in, String name) { return of(BitmapFactory.decodeStream(in)); }
    public static Drawable createFromPath(String path) { return path == null ? null : of(BitmapFactory.decodeFile(path)); }
    private static Drawable of(Bitmap picture) { return picture == null ? null : new BitmapDrawable(null, picture); }
}
