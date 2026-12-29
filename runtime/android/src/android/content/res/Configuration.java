package android.content.res;

import android.os.LocaleList;
import java.util.Locale;

public final class Configuration {
    public static final int KEYBOARD_QWERTY = 2;
    public static final int HARDKEYBOARDHIDDEN_NO = 1;
    public static final int TOUCHSCREEN_FINGER = 3;
    public static final int UI_MODE_TYPE_NORMAL = 1;
    public static final int UI_MODE_NIGHT_NO = 0x10;
    public static final int SCREENLAYOUT_SIZE_LARGE = 3;
    public static final int SCREENLAYOUT_LONG_YES = 0x20;

    public static final int ORIENTATION_UNDEFINED = 0;
    public static final int ORIENTATION_PORTRAIT = 1;
    public static final int ORIENTATION_LANDSCAPE = 2;

    public int orientation;
    public int densityDpi;
    public int screenWidthDp;
    public int screenHeightDp;
    public int smallestScreenWidthDp;
    public float fontScale = 1f;
    public int keyboard = KEYBOARD_QWERTY;
    public int keyboardHidden = HARDKEYBOARDHIDDEN_NO;
    public int hardKeyboardHidden = HARDKEYBOARDHIDDEN_NO;
    public int touchscreen = TOUCHSCREEN_FINGER;
    public int uiMode = UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_NO;
    public int screenLayout = SCREENLAYOUT_SIZE_LARGE | SCREENLAYOUT_LONG_YES;
    public Locale locale = Locale.getDefault();

    public Configuration() { }
    public Configuration(Configuration like) { setTo(like); }

    public void setTo(Configuration like) {
        orientation = like.orientation;
        densityDpi = like.densityDpi;
        screenWidthDp = like.screenWidthDp;
        screenHeightDp = like.screenHeightDp;
        smallestScreenWidthDp = like.smallestScreenWidthDp;
        fontScale = like.fontScale;
        keyboard = like.keyboard;
        keyboardHidden = like.keyboardHidden;
        hardKeyboardHidden = like.hardKeyboardHidden;
        touchscreen = like.touchscreen;
        uiMode = like.uiMode;
        screenLayout = like.screenLayout;
        locale = like.locale;
    }

    public LocaleList getLocales() { return new LocaleList(locale); }
    public void setLocales(LocaleList list) { if (!list.isEmpty()) locale = list.get(0); }
    public void setLocale(Locale value) { locale = value; }
    public void setToDefaults() { setTo(new Configuration()); }
    public boolean isLayoutSizeAtLeast(int size) { return (screenLayout & 0xf) >= size; }
    public boolean isNightModeActive() { return false; }
}
