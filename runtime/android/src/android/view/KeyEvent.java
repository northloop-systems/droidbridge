package android.view;

import android.os.Parcel;

/** A key that went down or up. */
public class KeyEvent extends InputEvent {
    public static final int ACTION_DOWN = 0;
    public static final int ACTION_UP = 1;
    public static final int ACTION_MULTIPLE = 2;

    public static final int KEYCODE_UNKNOWN = 0;
    public static final int KEYCODE_BACK = 4;
    public static final int KEYCODE_0 = 7;
    public static final int KEYCODE_9 = 16;
    public static final int KEYCODE_DPAD_UP = 19;
    public static final int KEYCODE_DPAD_DOWN = 20;
    public static final int KEYCODE_DPAD_LEFT = 21;
    public static final int KEYCODE_DPAD_RIGHT = 22;
    public static final int KEYCODE_A = 29;
    public static final int KEYCODE_Z = 54;
    public static final int KEYCODE_COMMA = 55;
    public static final int KEYCODE_PERIOD = 56;
    public static final int KEYCODE_TAB = 61;
    public static final int KEYCODE_SPACE = 62;
    public static final int KEYCODE_ENTER = 66;
    public static final int KEYCODE_DEL = 67;
    public static final int KEYCODE_GRAVE = 68;
    public static final int KEYCODE_AT = 77;
    public static final int KEYCODE_ESCAPE = 111;
    public static final int KEYCODE_FORWARD_DEL = 112;
    public static final int KEYCODE_CTRL_RIGHT = 114;
    public static final int KEYCODE_MOVE_HOME = 122;
    public static final int KEYCODE_MOVE_END = 123;
    public static final int KEYCODE_NUMPAD_0 = 144;
    public static final int KEYCODE_NUMPAD_9 = 153;
    public static final int KEYCODE_NUMPAD_ENTER = 160;

    public static final int META_SHIFT_ON = 0x1;
    public static final int META_ALT_ON = 0x2;
    public static final int META_CTRL_ON = 0x1000;
    public static final int META_CAPS_LOCK_ON = 0x100000;
    public static final int FLAG_CANCELED = 0x20;
    public static final int FLAG_LONG_PRESS = 0x80;

    /** Who hears of keys. */
    public interface Callback {
        boolean onKeyDown(int code, KeyEvent event);
        default boolean onKeyLongPress(int code, KeyEvent event) { return false; }
        boolean onKeyUp(int code, KeyEvent event);
        default boolean onKeyMultiple(int code, int count, KeyEvent event) { return false; }
    }

    private int action;
    private final int keyCode;
    private final long downTime;
    private final long eventTime;
    private final int repeat;
    private final int meta;
    private final int device;
    private final int scan;
    private final int flags;
    private int source;
    /** What the user's own keyboard typed with it, or -1 if nobody knows. */
    private int typed = -1;
    private boolean tracking;

    public KeyEvent(int action, int keyCode) { this(0, 0, action, keyCode, 0); }
    public KeyEvent(long downTime, long eventTime, int action, int keyCode, int repeat) { this(downTime, eventTime, action, keyCode, repeat, 0); }
    public KeyEvent(long downTime, long eventTime, int action, int keyCode, int repeat, int meta) { this(downTime, eventTime, action, keyCode, repeat, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0); }
    public KeyEvent(long downTime, long eventTime, int action, int keyCode, int repeat, int meta, int device, int scan) { this(downTime, eventTime, action, keyCode, repeat, meta, device, scan, 0); }
    public KeyEvent(long downTime, long eventTime, int action, int keyCode, int repeat, int meta, int device, int scan, int flags) {
        this(downTime, eventTime, action, keyCode, repeat, meta, device, scan, flags, InputDevice.SOURCE_KEYBOARD);
    }
    public KeyEvent(long downTime, long eventTime, int action, int keyCode, int repeat, int meta, int device, int scan, int flags, int source) {
        this.downTime = downTime;
        this.eventTime = eventTime;
        this.action = action;
        this.keyCode = keyCode;
        this.repeat = repeat;
        this.meta = meta;
        this.device = device;
        this.scan = scan;
        this.flags = flags;
        this.source = source;
    }
    public KeyEvent(KeyEvent like) { this(like, like.action, like.eventTime, like.repeat, like.flags, like.keyCode); }
    @Deprecated public KeyEvent(KeyEvent like, long time, int repeat) { this(like, like.action, time, repeat, like.flags, like.keyCode); }
    private KeyEvent(KeyEvent like, int action, long time, int repeat, int flags, int keyCode) {
        this(like.downTime, time, action, keyCode, repeat, like.meta, like.device, like.scan, flags, like.source);
        typed = like.typed;
    }
    /** One that the user made, who may have another keyboard than an American one. */
    public static KeyEvent ddbTyped(long down, long time, int action, int code, int repeat, int meta, int typed) {
        KeyEvent made = new KeyEvent(down, time, action, code, repeat, meta, InputDevice.DDB_KEYBOARD, 0);
        made.typed = typed;
        return made;
    }
    /** The key that Android presses instead when nobody wanted this one. */
    public KeyEvent ddbAs(int code) {
        KeyEvent made = new KeyEvent(this, action, eventTime, repeat, flags, code);
        made.typed = 0;
        return made;
    }

    public static KeyEvent changeAction(KeyEvent event, int action) { return new KeyEvent(event, action, event.eventTime, event.repeat, event.flags, event.keyCode); }
    public static KeyEvent changeFlags(KeyEvent event, int flags) { return new KeyEvent(event, event.action, event.eventTime, event.repeat, flags, event.keyCode); }
    public static KeyEvent changeTimeRepeat(KeyEvent event, long time, int repeat) { return new KeyEvent(event, event.action, time, repeat, event.flags, event.keyCode); }
    public static KeyEvent changeTimeRepeat(KeyEvent event, long time, int repeat, int flags) { return new KeyEvent(event, event.action, time, repeat, flags, event.keyCode); }

    @Override public final int getDeviceId() { return device; }
    @Override public final int getSource() { return source; }
    @Override public final void setSource(int value) { source = value; }
    @Override public final long getEventTime() { return eventTime; }
    public final long getDownTime() { return downTime; }
    public final int getAction() { return action; }
    public final int getKeyCode() { return keyCode; }
    public final int getScanCode() { return scan; }
    public final int getRepeatCount() { return repeat; }
    public final int getFlags() { return flags; }
    public final boolean isCanceled() { return (flags & FLAG_CANCELED) != 0; }
    public final boolean isLongPress() { return (flags & FLAG_LONG_PRESS) != 0; }
    public final void startTracking() { tracking = true; }
    public final boolean isTracking() { return tracking; }
    public final boolean isSystem() { return keyCode == KEYCODE_BACK; }

    public final int getMetaState() { return meta; }
    public final int getModifiers() { return meta & 0x770ff; }
    public final boolean hasNoModifiers() { return getModifiers() == 0; }
    public final boolean isShiftPressed() { return (meta & META_SHIFT_ON) != 0; }
    public final boolean isAltPressed() { return (meta & META_ALT_ON) != 0; }
    public final boolean isCtrlPressed() { return (meta & META_CTRL_ON) != 0; }
    public final boolean isCapsLockOn() { return (meta & META_CAPS_LOCK_ON) != 0; }

    public final KeyCharacterMap getKeyCharacterMap() { return KeyCharacterMap.load(device); }
    public int getUnicodeChar() { return typed >= 0 ? typed : getUnicodeChar(meta); }
    public int getUnicodeChar(int state) { return typed >= 0 && state == meta ? typed : getKeyCharacterMap().get(keyCode, state); }
    public boolean isPrintingKey() { return typed > 0 ? typed > ' ' : getKeyCharacterMap().isPrintingKey(keyCode); }
    public char getNumber() { return getKeyCharacterMap().getNumber(keyCode); }
    public char getDisplayLabel() { return getKeyCharacterMap().getDisplayLabel(keyCode); }
    @Deprecated public final String getCharacters() { return null; }

    public static final boolean isGamepadButton(int code) { return code >= 96 && code <= 110 || code >= 188 && code <= 203; }
    public static boolean isModifierKey(int code) { return code >= 57 && code <= 60 || code == 63 || code == 78 || code >= 113 && code <= 119; }
    public static int getMaxKeyCode() { return 324; }

    public final boolean dispatch(Callback to) {
        if (action == ACTION_DOWN) return isLongPress() && tracking && to.onKeyLongPress(keyCode, this) || to.onKeyDown(keyCode, this);
        return action == ACTION_UP ? to.onKeyUp(keyCode, this) : to.onKeyMultiple(keyCode, repeat, this);
    }
    @Override public void writeToParcel(Parcel out, int kind) { throw new UnsupportedOperationException("no other app is there to read it"); }
    @Override public String toString() { return "KeyEvent { action=" + action + ", keyCode=" + keyCode + ", repeatCount=" + repeat + ", metaState=" + meta + " }"; }
}
