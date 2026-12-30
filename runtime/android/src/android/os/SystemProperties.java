package android.os;

import java.util.HashMap;
import java.util.Map;

/** The system's settings. Android has this class too, but does not document it. */
public class SystemProperties {
    private static final Map<String, String> KNOWN = new HashMap<>();
    static {
        KNOWN.put("ro.build.fingerprint", Build.FINGERPRINT);
        KNOWN.put("ro.build.tags", Build.TAGS);
        KNOWN.put("ro.build.type", Build.TYPE);
        KNOWN.put("ro.build.version.release", Build.VERSION.RELEASE);
        KNOWN.put("ro.build.version.sdk", Build.VERSION.SDK);
        KNOWN.put("ro.hardware", Build.HARDWARE);
        KNOWN.put("ro.product.brand", Build.BRAND);
        KNOWN.put("ro.product.cpu.abi", Build.CPU_ABI);
        KNOWN.put("ro.product.cpu.abilist", Build.CPU_ABI);
        KNOWN.put("ro.product.device", Build.DEVICE);
        KNOWN.put("ro.product.manufacturer", Build.MANUFACTURER);
        KNOWN.put("ro.product.model", Build.MODEL);
        KNOWN.put("ro.product.name", Build.PRODUCT);
    }

    private SystemProperties() { }

    public static String get(String key) { return get(key, ""); }

    /** With the caller's own answer for a setting that this system does not have. */
    public static String get(String key, String missing) {
        String value = KNOWN.get(key);
        if (value != null) return value;
        return missing == null ? "" : missing;
    }

    public static int getInt(String key, int missing) {
        try { return Integer.decode(get(key)); } catch (NumberFormatException e) { return missing; }
    }

    public static long getLong(String key, long missing) {
        try { return Long.decode(get(key)); } catch (NumberFormatException e) { return missing; }
    }

    public static boolean getBoolean(String key, boolean missing) {
        switch (get(key)) {
            case "1": case "y": case "yes": case "on": case "true": return true;
            case "0": case "n": case "no": case "off": case "false": return false;
            default: return missing;
        }
    }

    public static void set(String key, String value) { throw new RuntimeException("Apps cannot change the system's settings"); }
}
