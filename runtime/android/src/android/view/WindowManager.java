package android.view;

public interface WindowManager {
    class LayoutParams {
        public int flags;
        public int layoutInDisplayCutoutMode;
        public float screenBrightness = -1f;
    }

    Display getDefaultDisplay();
}
