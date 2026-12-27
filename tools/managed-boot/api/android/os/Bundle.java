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

    public void putByte(String key, byte value) { values.put(key, value); }
    public byte getByte(String key) { return getByte(key, (byte) 0); }
    public byte getByte(String key, byte fallback) {
        Object value = values.get(key);
        return value instanceof Byte ? (Byte) value : fallback;
    }

    public void putShort(String key, short value) { values.put(key, value); }
    public short getShort(String key) { return getShort(key, (short) 0); }
    public short getShort(String key, short fallback) {
        Object value = values.get(key);
        return value instanceof Short ? (Short) value : fallback;
    }

    public void putChar(String key, char value) { values.put(key, value); }
    public char getChar(String key) { return getChar(key, '\0'); }
    public char getChar(String key, char fallback) {
        Object value = values.get(key);
        return value instanceof Character ? (Character) value : fallback;
    }

    public void putLong(String key, long value) { values.put(key, value); }
    public long getLong(String key) { return getLong(key, 0L); }
    public long getLong(String key, long fallback) {
        Object value = values.get(key);
        return value instanceof Long ? (Long) value : fallback;
    }

    public void putFloat(String key, float value) { values.put(key, value); }
    public float getFloat(String key) { return getFloat(key, 0f); }
    public float getFloat(String key, float fallback) {
        Object value = values.get(key);
        return value instanceof Float ? (Float) value : fallback;
    }

    public void putDouble(String key, double value) { values.put(key, value); }
    public double getDouble(String key) { return getDouble(key, 0d); }
    public double getDouble(String key, double fallback) {
        Object value = values.get(key);
        return value instanceof Double ? (Double) value : fallback;
    }

    public void remove(String key) { values.remove(key); }
    public void putAll(Bundle source) { values.putAll(source.values); }
    public boolean isEmpty() { return values.isEmpty(); }

    public Set<String> keySet() { return Collections.unmodifiableSet(new LinkedHashSet<>(values.keySet())); }
    public boolean containsKey(String key) { return values.containsKey(key); }
    public int size() { return values.size(); }
}
