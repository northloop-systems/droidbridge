package android.view;

import android.graphics.Insets;

/** The edges that Android needs for itself: none, as there are no bars, no notch and no keyboard on the screen. */
public final class WindowInsets {
    public static final WindowInsets CONSUMED = new WindowInsets();

    public static final class Type {
        private Type() { }
        public static int statusBars() { return 1; }
        public static int navigationBars() { return 1 << 1; }
        public static int captionBar() { return 1 << 2; }
        public static int ime() { return 1 << 3; }
        public static int systemGestures() { return 1 << 4; }
        public static int mandatorySystemGestures() { return 1 << 5; }
        public static int tappableElement() { return 1 << 6; }
        public static int displayCutout() { return 1 << 7; }
        public static int systemBars() { return statusBars() | navigationBars() | captionBar(); }
    }

    public static final class Builder {
        public Builder() { }
        public Builder(WindowInsets like) { }
        public Builder setInsets(int types, Insets value) { return this; }
        public Builder setSystemWindowInsets(Insets value) { return this; }
        public WindowInsets build() { return new WindowInsets(); }
    }

    WindowInsets() { }
    public WindowInsets(WindowInsets like) { }

    public Insets getInsets(int types) { return Insets.NONE; }
    public Insets getInsetsIgnoringVisibility(int types) { return Insets.NONE; }
    public boolean isVisible(int types) { return false; }
    public Insets getSystemWindowInsets() { return Insets.NONE; }
    public Insets getStableInsets() { return Insets.NONE; }
    public Insets getSystemGestureInsets() { return Insets.NONE; }
    public Insets getMandatorySystemGestureInsets() { return Insets.NONE; }
    public Insets getTappableElementInsets() { return Insets.NONE; }
    public int getSystemWindowInsetLeft() { return 0; }
    public int getSystemWindowInsetTop() { return 0; }
    public int getSystemWindowInsetRight() { return 0; }
    public int getSystemWindowInsetBottom() { return 0; }
    public boolean hasInsets() { return false; }
    public boolean hasSystemWindowInsets() { return false; }
    public boolean isConsumed() { return true; }
    public boolean isRound() { return false; }
    /** Null, as there is none. */
    public DisplayCutout getDisplayCutout() { return null; }
    public WindowInsets consumeSystemWindowInsets() { return this; }
    public WindowInsets consumeStableInsets() { return this; }
    public WindowInsets consumeDisplayCutout() { return this; }
    public WindowInsets replaceSystemWindowInsets(int left, int top, int right, int bottom) { return this; }
    public WindowInsets inset(int left, int top, int right, int bottom) { return this; }

    @Override public boolean equals(Object other) { return other instanceof WindowInsets; }
    @Override public int hashCode() { return 1; }
}
