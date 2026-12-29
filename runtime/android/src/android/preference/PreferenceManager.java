package android.preference;

import android.content.Context;
import android.content.SharedPreferences;

/** Only the settings that an app shares by default. */
public class PreferenceManager {
    PreferenceManager() { }

    public static String getDefaultSharedPreferencesName(Context context) { return context.getPackageName() + "_preferences"; }
    public static SharedPreferences getDefaultSharedPreferences(Context context) {
        return context.getSharedPreferences(getDefaultSharedPreferencesName(context), Context.MODE_PRIVATE);
    }
}
