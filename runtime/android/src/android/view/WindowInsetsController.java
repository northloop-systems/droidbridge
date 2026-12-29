package android.view;

public interface WindowInsetsController {
    void show(int types);
    void hide(int types);
    void setSystemBarsBehavior(int behavior);
    int getSystemBarsBehavior();
    void setSystemBarsAppearance(int appearance, int mask);
    int getSystemBarsAppearance();
}
