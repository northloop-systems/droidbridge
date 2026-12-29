package android.view;

import android.os.IBinder;

public interface WindowManager extends ViewManager {
    class LayoutParams extends ViewGroup.LayoutParams {
        public static final int TYPE_APPLICATION = 2;

        public int x;
        public int y;
        public int type = TYPE_APPLICATION;
        public int flags;
        public int gravity;
        public int format;
        public int softInputMode;
        public int layoutInDisplayCutoutMode;
        public int windowAnimations;
        public int systemUiVisibility;
        public int preferredDisplayModeId;
        public float preferredRefreshRate;
        public float alpha = 1f;
        public float dimAmount = 1f;
        public float screenBrightness = -1f;
        public float buttonBrightness = -1f;
        public IBinder token;
        public String packageName;

        public LayoutParams() { super(MATCH_PARENT, MATCH_PARENT); }
        public LayoutParams(int type) {
            this();
            this.type = type;
        }
        public LayoutParams(int type, int flags) {
            this(type);
            this.flags = flags;
        }
        public LayoutParams(int width, int height, int type, int flags, int format) {
            this(type, flags);
            this.width = width;
            this.height = height;
            this.format = format;
        }
    }

    Display getDefaultDisplay();
    WindowMetrics getCurrentWindowMetrics();
    WindowMetrics getMaximumWindowMetrics();
    void removeViewImmediate(View view);
}
