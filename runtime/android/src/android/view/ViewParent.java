package android.view;

public interface ViewParent {
    ViewParent getParent();
    void requestLayout();
    void bringChildToFront(View child);
    void requestDisallowInterceptTouchEvent(boolean refuse);
}
