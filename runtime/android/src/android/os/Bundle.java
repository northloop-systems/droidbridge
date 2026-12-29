package android.os;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Set;

/** In-process typed value subset; no Android Parcel or binder transfer. */
public final class Bundle {
    private final LinkedHashMap<String, Object> values;

    public Bundle() { values = new LinkedHashMap<>(); }
    public Bundle(Bundle source) { values = new LinkedHashMap<>(source.values); }

    public void putString(String key, String value) { values.put(key, value); }
    public void putInt(String key, int value) { values.put(key, value); }
    public void putBoolean(String key, boolean value) { values.put(key, value); }
    public void putFloat(String key, float value) { values.put(key, value); }
    public float getFloat(String key) { return getFloat(key, 0); }
    public float getFloat(String key, float fallback) {
        Object value = values.get(key);
        return value instanceof Float ? (Float) value : fallback;
    }

    public String getString(String key) {
        Object value = values.get(key);
        return value instanceof String ? (String) value : null;
    }

    public String getString(String key, String fallback) {
        String value = getString(key);
        return value == null ? fallback : value;
    }

    public int getInt(String key) { return getInt(key, 0); }
    public int getInt(String key, int fallback) {
        Object value = values.get(key);
        return value instanceof Integer ? (Integer) value : fallback;
    }

    public boolean getBoolean(String key) { return getBoolean(key, false); }
    public boolean getBoolean(String key, boolean fallback) {
        Object value = values.get(key);
        return value instanceof Boolean ? (Boolean) value : fallback;
    }

    public Set<String> keySet() { return Collections.unmodifiableSet(new LinkedHashSet<>(values.keySet())); }
    public boolean containsKey(String key) { return values.containsKey(key); }
    public int size() { return values.size(); }
}
