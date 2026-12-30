package android.view;

/** What the user can use here: the pointer, which touches the screen and has a wheel, and the keyboard. */
public final class InputDevice {
    public static final int KEYBOARD_TYPE_NONE = 0;
    public static final int KEYBOARD_TYPE_ALPHABETIC = 2;
    public static final int SOURCE_KEYBOARD = 0x101;
    public static final int SOURCE_TOUCHSCREEN = 0x1002;
    public static final int SOURCE_MOUSE = 0x2002;

    public static final int DDB_SCREEN = 1, DDB_MOUSE = 2, DDB_KEYBOARD = 3;
    private static final InputDevice[] ALL = {
        new InputDevice(DDB_SCREEN, "screen", SOURCE_TOUCHSCREEN), new InputDevice(DDB_MOUSE, "mouse", SOURCE_MOUSE), new InputDevice(DDB_KEYBOARD, "keyboard", SOURCE_KEYBOARD)};

    private final int id;
    private final String name;
    private final int sources;

    private InputDevice(int id, String name, int sources) {
        this.id = id;
        this.name = name;
        this.sources = sources;
    }
    public static int[] getDeviceIds() { return new int[] {DDB_SCREEN, DDB_MOUSE, DDB_KEYBOARD}; }
    public static InputDevice getDevice(int id) {
        for (InputDevice each : ALL) if (each.id == id) return each;
        return null;
    }

    public int getId() { return id; }
    public String getName() { return "DroidBridge " + name; }
    public String getDescriptor() { return "droidbridge-" + name; }
    public int getSources() { return sources; }
    public boolean supportsSource(int source) { return (sources & source) == source; }
    public int getKeyboardType() { return sources == SOURCE_KEYBOARD ? KEYBOARD_TYPE_ALPHABETIC : KEYBOARD_TYPE_NONE; }
    public KeyCharacterMap getKeyCharacterMap() { return KeyCharacterMap.load(id); }
    public boolean isVirtual() { return false; }
    public boolean isExternal() { return sources != SOURCE_TOUCHSCREEN; }
    public boolean isEnabled() { return true; }
    public boolean[] hasKeys(int... codes) {
        boolean[] has = new boolean[codes.length];
        for (int i = 0; i < codes.length; i++) has[i] = sources == SOURCE_KEYBOARD && !KeyEvent.isGamepadButton(codes[i]);
        return has;
    }
}
