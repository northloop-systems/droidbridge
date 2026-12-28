package android.widget;

import android.content.Context;
import android.view.ViewGroup;

public class FrameLayout extends ViewGroup {
    public FrameLayout(Context owner) { super(owner); }

    public static class LayoutParams extends ViewGroup.LayoutParams {
        public int gravity = -1;
        public LayoutParams(int width, int height, int gravity) { super(width, height); this.gravity = gravity; }
        public LayoutParams(int width, int height) { super(width, height); }
    }
}
