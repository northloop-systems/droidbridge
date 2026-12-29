package android.os;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Set;

/** Values with names. Asking for one as another type gives the fallback. */
public class BaseBundle {
    final LinkedHashMap<String, Object> values = new LinkedHashMap<>();

    BaseBundle() { }

    final <T> T typed(Class<T> type, String key, T fallback) {
        Object value = values.get(key);
        return type.isInstance(value) ? type.cast(value) : fallback;
    }

    public Object get(String key) { return values.get(key); }
    public void remove(String key) { values.remove(key); }
    public void clear() { values.clear(); }
    public boolean isEmpty() { return values.isEmpty(); }
    public int size() { return values.size(); }
    public boolean containsKey(String key) { return values.containsKey(key); }
    public Set<String> keySet() { return Collections.unmodifiableSet(new LinkedHashSet<>(values.keySet())); }
    @Override public String toString() { return "Bundle" + values; }

    public void putBoolean(String key, boolean value) { values.put(key, value); }
    public boolean getBoolean(String key) { return getBoolean(key, false); }
    public boolean getBoolean(String key, boolean fallback) { return typed(Boolean.class, key, fallback); }
    public void putInt(String key, int value) { values.put(key, value); }
    public int getInt(String key) { return getInt(key, 0); }
    public int getInt(String key, int fallback) { return typed(Integer.class, key, fallback); }
    public void putLong(String key, long value) { values.put(key, value); }
    public long getLong(String key) { return getLong(key, 0L); }
    public long getLong(String key, long fallback) { return typed(Long.class, key, fallback); }
    public void putDouble(String key, double value) { values.put(key, value); }
    public double getDouble(String key) { return getDouble(key, 0.0); }
    public double getDouble(String key, double fallback) { return typed(Double.class, key, fallback); }
    public void putString(String key, String value) { values.put(key, value); }
    public String getString(String key) { return typed(String.class, key, null); }
    public String getString(String key, String fallback) { return typed(String.class, key, fallback); }
    public void putBooleanArray(String key, boolean[] value) { values.put(key, value); }
    public boolean[] getBooleanArray(String key) { return typed(boolean[].class, key, null); }
    public void putIntArray(String key, int[] value) { values.put(key, value); }
    public int[] getIntArray(String key) { return typed(int[].class, key, null); }
    public void putLongArray(String key, long[] value) { values.put(key, value); }
    public long[] getLongArray(String key) { return typed(long[].class, key, null); }
    public void putDoubleArray(String key, double[] value) { values.put(key, value); }
    public double[] getDoubleArray(String key) { return typed(double[].class, key, null); }
    public void putStringArray(String key, String[] value) { values.put(key, value); }
    public String[] getStringArray(String key) { return typed(String[].class, key, null); }
}
