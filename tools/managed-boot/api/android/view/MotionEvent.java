package android.view;

/** Bounded single-pointer event used by DDB's package runtime fixture. */
public final class MotionEvent extends InputEvent {
    public static final int ACTION_DOWN = 0;
    public static final int ACTION_UP = 1;
    public static final int ACTION_MOVE = 2;
    private final int action;
    private final float x;
    private final float y;

    public MotionEvent(int action, float x, float y) {
        if (action < ACTION_DOWN || action > ACTION_MOVE
            || !Float.isFinite(x) || !Float.isFinite(y) || x < 0 || y < 0) {
            throw new IllegalArgumentException("invalid pointer");
        }
        this.action = action;
        this.x = x;
        this.y = y;
    }

    @Override public int getSource() { return 0x1002; } // SOURCE_TOUCHSCREEN
    public int getAction() { return action; }
    public int getActionMasked() { return action; }
    public float getX() { return x; }
    public float getY() { return y; }
}
