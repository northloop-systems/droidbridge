package android.view;

/** What the keys type where nobody pressed one: those of an American keyboard. */
public class KeyCharacterMap {
    public static final int VIRTUAL_KEYBOARD = -1;
    public static final int FULL = 4;
    /** The keys from the comma on, without and with shift. A zero is no letter. */
    private static final String PLAIN = "`-=[]\\;'/@", SHIFTED = "~_+{}|:\"?@", DIGITS = ")!@#$%^&*(";

    private static final KeyCharacterMap ONLY = new KeyCharacterMap();
    private KeyCharacterMap() { }
    public static KeyCharacterMap load(int device) { return ONLY; }

    /** The letter, or 0 if the key has none. */
    public int get(int code, int meta) {
        if ((meta & (KeyEvent.META_CTRL_ON | KeyEvent.META_ALT_ON)) != 0) return 0;
        boolean shift = (meta & KeyEvent.META_SHIFT_ON) != 0;
        if (code >= KeyEvent.KEYCODE_A && code <= KeyEvent.KEYCODE_Z) return code - KeyEvent.KEYCODE_A + (shift != ((meta & KeyEvent.META_CAPS_LOCK_ON) != 0) ? 'A' : 'a');
        if (code >= KeyEvent.KEYCODE_0 && code <= KeyEvent.KEYCODE_9) return shift ? DIGITS.charAt(code - KeyEvent.KEYCODE_0) : '0' + code - KeyEvent.KEYCODE_0;
        if (code >= KeyEvent.KEYCODE_NUMPAD_0 && code <= KeyEvent.KEYCODE_NUMPAD_9) return '0' + code - KeyEvent.KEYCODE_NUMPAD_0;
        if (code >= KeyEvent.KEYCODE_GRAVE && code <= KeyEvent.KEYCODE_AT) return (shift ? SHIFTED : PLAIN).charAt(code - KeyEvent.KEYCODE_GRAVE);
        switch (code) {
            case KeyEvent.KEYCODE_COMMA: return shift ? '<' : ',';
            case KeyEvent.KEYCODE_PERIOD: return shift ? '>' : '.';
            case KeyEvent.KEYCODE_SPACE: return ' ';
            case KeyEvent.KEYCODE_ENTER: return '\n';
            case KeyEvent.KEYCODE_TAB: return '\t';
            default: return 0;
        }
    }
    public char getNumber(int code) { return Character.isDigit(get(code, 0)) ? (char) get(code, 0) : 0; }
    public char getDisplayLabel(int code) { return (char) Character.toUpperCase(get(code, 0)); }
    public boolean isPrintingKey(int code) { return get(code, 0) > ' '; }
    public int getKeyboardType() { return FULL; }
    public static boolean deviceHasKey(int code) { return !KeyEvent.isGamepadButton(code); }
    public static boolean[] deviceHasKeys(int[] codes) {
        boolean[] has = new boolean[codes.length];
        for (int i = 0; i < codes.length; i++) has[i] = deviceHasKey(codes[i]);
        return has;
    }
}
