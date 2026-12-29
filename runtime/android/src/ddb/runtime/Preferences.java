package ddb.runtime;

import android.content.SharedPreferences;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.WeakHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;

/** One file of settings, all of which are kept in memory. */
final class Preferences implements SharedPreferences {
    private final AppStorage storage;
    private final String name;
    /** Android does not keep listeners alive either. */
    private final Set<OnSharedPreferenceChangeListener> listeners =
            Collections.newSetFromMap(new WeakHashMap<OnSharedPreferenceChangeListener, Boolean>());
    /** Never changed, only replaced. The same is true of the sets in it. */
    private volatile Map<String, Object> values;

    Preferences(AppStorage storage, String name) {
        this.storage = storage;
        this.name = name;
        values = storage.readPreferences(name);
    }

    private Map<String, Object> current() {
        storage.requireOpen();
        return values;
    }

    @Override public Map<String, ?> getAll() { return new HashMap<>(current()); }
    @Override public boolean contains(String key) { return current().containsKey(key); }
    @Override public String getString(String key, String fallback) { return (String) current().getOrDefault(key, fallback); }
    @Override public boolean getBoolean(String key, boolean fallback) { return (Boolean) current().getOrDefault(key, fallback); }
    @Override public int getInt(String key, int fallback) { return (Integer) current().getOrDefault(key, fallback); }
    @Override public long getLong(String key, long fallback) { return (Long) current().getOrDefault(key, fallback); }
    @Override public float getFloat(String key, float fallback) { return (Float) current().getOrDefault(key, fallback); }
    @SuppressWarnings("unchecked")
    @Override public Set<String> getStringSet(String key, Set<String> fallback) {
        return (Set<String>) current().getOrDefault(key, fallback);
    }

    @Override public synchronized void registerOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener listener) {
        storage.requireOpen();
        listeners.add(Objects.requireNonNull(listener, "listener"));
    }
    @Override public synchronized void unregisterOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener listener) {
        listeners.remove(listener);
    }

    @Override public Editor edit() {
        storage.requireOpen();
        return new Changes();
    }

    /** Puts the changes into effect at once, and gives the keys that they changed. */
    private synchronized Future<Boolean> apply(Changes changes, List<String> changed) {
        Map<String, Object> next = new HashMap<>(current());
        changes.moveTo(next, changed);
        Future<Boolean> written = storage.writePreferences(name, next);
        values = next;
        return written;
    }

    private void tellListeners(List<String> changed) {
        List<OnSharedPreferenceChangeListener> all;
        synchronized (this) { all = new ArrayList<>(listeners); }
        if (all.isEmpty() || changed.isEmpty()) return;
        Runnable tell = () -> {
            for (String key : changed)
                for (OnSharedPreferenceChangeListener listener : all) listener.onSharedPreferenceChanged(this, key);
        };
        Looper main = Looper.getMainLooper();
        if (main == Looper.myLooper()) tell.run();
        else if (!new Handler(main).post(tell)) throw new IllegalStateException("the main thread takes no more work");
    }

    private final class Changes implements Editor {
        /** Null is for those to remove. */
        private final Map<String, Object> pending = new LinkedHashMap<>();
        private boolean clear;

        private synchronized Editor put(String key, Object value) {
            pending.put(Objects.requireNonNull(key, "key"), value);
            return this;
        }
        @Override public Editor putString(String key, String value) { return put(key, value); }
        @Override public Editor putInt(String key, int value) { return put(key, value); }
        @Override public Editor putLong(String key, long value) { return put(key, value); }
        @Override public Editor putFloat(String key, float value) { return put(key, value); }
        @Override public Editor putBoolean(String key, boolean value) { return put(key, value); }
        @Override public Editor putStringSet(String key, Set<String> value) {
            if (value == null) return remove(key);
            Set<String> copy = new HashSet<>(value);
            if (copy.contains(null)) throw new NullPointerException("null in a set of strings");
            return put(key, Collections.unmodifiableSet(copy));
        }
        @Override public Editor remove(String key) { return put(key, null); }
        @Override public synchronized Editor clear() {
            clear = true;
            return this;
        }

        /** Whatever the order of the calls was, clear comes first. Listeners hear of it as null. */
        synchronized void moveTo(Map<String, Object> next, List<String> changed) {
            if (clear) {
                next.clear();
                changed.add(null);
                clear = false;
            }
            pending.forEach((key, value) -> {
                Object old = value == null ? next.remove(key) : next.put(key, value);
                if (!Objects.equals(old, value)) changed.add(key);
            });
            pending.clear();
        }

        @Override public void apply() {
            List<String> changed = new ArrayList<>();
            Preferences.this.apply(this, changed);
            tellListeners(changed);
        }
        @Override public boolean commit() {
            List<String> changed = new ArrayList<>();
            boolean written = wasWritten(Preferences.this.apply(this, changed));
            tellListeners(changed);
            return written;
        }
    }

    private static boolean wasWritten(Future<Boolean> result) {
        try {
            return result.get();
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            return false;
        } catch (ExecutionException failure) {
            throw new IllegalStateException(failure.getCause());
        }
    }
}
