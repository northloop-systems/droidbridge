package android.view;

public interface WindowManager {
    class LayoutParams extends ViewGroup.LayoutParams {
        public int flags;
        public int layoutInDisplayCutoutMode;
        public float screenBrightness = -1f;

        public LayoutParams() { super(MATCH_PARENT, MATCH_PARENT); }
    }

    Display getDefaultDisplay();
}
