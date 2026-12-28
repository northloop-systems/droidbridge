package android.view;

public interface WindowManager {
    class LayoutParams {
        public float screenBrightness = -1f;
        public int flags, layoutInDisplayCutoutMode;
    }
    Display getDefaultDisplay();
}
