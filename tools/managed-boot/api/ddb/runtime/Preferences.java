package ddb.runtime;

import android.content.SharedPreferences;
import android.os.Handler;
import android.os.Looper;
import java.util.*;
import java.util.concurrent.*;

final class Preferences implements SharedPreferences {
    private final AppStorage storage;
    private final String name;
    private final Set<OnSharedPreferenceChangeListener> listeners =
            Collections.newSetFromMap(new WeakHashMap<OnSharedPreferenceChangeListener, Boolean>());
    // Published maps and their set values are never mutated after publication.
    private volatile Map<String, Object> values;

    Preferences(AppStorage storage, String name) {
        this.storage = storage;
        this.name = name;
        values = storage.read(name);
    }

    private Map<String, Object> current() {
        storage.active();
        return values;
    }

    public Map<String, ?> getAll() { return new HashMap<>(current()); }
    public boolean contains(String k) { return current().containsKey(k); }
    public String getString(String k, String d) { return (String) current().getOrDefault(k, d); }
    public boolean getBoolean(String k, boolean d) { return (Boolean) current().getOrDefault(k, d); }
    public int getInt(String k, int d) { return (Integer) current().getOrDefault(k, d); }
    public long getLong(String k, long d) { return (Long) current().getOrDefault(k, d); }
    public float getFloat(String k, float d) { return (Float) current().getOrDefault(k, d); }
    @SuppressWarnings("unchecked")
    public Set<String> getStringSet(String k, Set<String> d) {
        return (Set<String>) current().getOrDefault(k, d);
    }

    public synchronized void registerOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener l) {
        storage.active();
        listeners.add(Objects.requireNonNull(l));
    }
    public synchronized void unregisterOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener l) {
        listeners.remove(l);
    }
    public Editor edit() { storage.active(); return new Changes(); }

    private final class Changes implements Editor {
        private final Map<String, Object> pending = new LinkedHashMap<>();
        private boolean clear;

        private synchronized Editor put(String k, Object v) {
            pending.put(Objects.requireNonNull(k), v);
            return this;
        }
        public Editor putString(String k, String v) { return put(k, v); }
        public Editor putInt(String k, int v) { return put(k, v); }
        public Editor putLong(String k, long v) { return put(k, v); }
        public Editor putFloat(String k, float v) { return put(k, v); }
        public Editor putBoolean(String k, boolean v) { return put(k, v); }
        public Editor putStringSet(String k, Set<String> v) {
            if (v == null) return remove(k);
            Set<String> copy = new HashSet<>(v);
            if (copy.contains(null)) throw new NullPointerException("null set element");
            return put(k, Collections.unmodifiableSet(copy));
        }
        public Editor remove(String k) { return put(k, null); }
        public synchronized Editor clear() { clear = true; return this; }
        public boolean commit() { return publish(true); }
        public void apply() { publish(false); }

        private boolean publish(boolean wait) {
            List<String> keys = new ArrayList<>();
            List<OnSharedPreferenceChangeListener> notify;
            Future<Boolean> disk;
            synchronized (Preferences.this) {
                Map<String, Object> next = new HashMap<>(current());
                synchronized (this) {
                    if (clear) {
                        next.clear();
                        keys.add(null);
                        clear = false;
                    }
                    pending.forEach((k, v) -> {
                        Object old = v == null ? next.remove(k) : next.put(k, v);
                        if (!Objects.equals(old, v)) keys.add(k);
                    });
                    pending.clear();
                }
                disk = storage.save(name, next);
                values = next;
                notify = new ArrayList<>(listeners);
            }
            boolean ok = true;
            if (wait) {
                try { ok = disk.get(); }
                catch (InterruptedException e) { Thread.currentThread().interrupt(); ok = false; }
                catch (ExecutionException e) { throw new IllegalStateException(e.getCause()); }
            }
            if (!notify.isEmpty() && !keys.isEmpty()) {
                Runnable deliver = () -> {
                    for (String key : keys)
                        for (OnSharedPreferenceChangeListener listener : notify)
                            listener.onSharedPreferenceChanged(Preferences.this, key);
                };
                Looper main = Looper.getMainLooper();
                if (main == Looper.myLooper()) deliver.run();
                else if (!new Handler(main).post(deliver)) throw new IllegalStateException("main looper stopped");
            }
            return ok;
        }
    }
}
