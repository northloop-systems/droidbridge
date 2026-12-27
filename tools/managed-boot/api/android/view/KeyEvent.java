package android.view;

/** Single key transition from the local keyboard. */
public final class KeyEvent extends InputEvent {
    public static final int ACTION_DOWN = 0;
    public static final int ACTION_UP = 1;
    private final int action;
    private final int keyCode;

    public KeyEvent(int action, int keyCode) {
        if ((action != ACTION_DOWN && action != ACTION_UP) || keyCode < 0)
            throw new IllegalArgumentException("invalid key transition");
        this.action = action;
        this.keyCode = keyCode;
    }

    public int getAction() { return action; }
    public int getKeyCode() { return keyCode; }
    @Override public int getSource() { return 0x101; } // SOURCE_KEYBOARD
}
