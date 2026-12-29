package org.json;

import java.lang.reflect.Array;
import java.util.Collection;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/** Named values, in the order in which they came. */
public class JSONObject {
    /** Unlike Java's null, which means that there is no value. */
    public static final Object NULL = new Object() {
        @Override public boolean equals(Object other) { return other == this || other == null; }
        @Override public int hashCode() { return 0; }
        @Override public String toString() { return "null"; }
    };

    private final Map<String, Object> all = new LinkedHashMap<>();

    public JSONObject() { }
    public JSONObject(Map<?, ?> from) {
        for (Map.Entry<?, ?> entry : from.entrySet()) all.put((String) Objects.requireNonNull(entry.getKey(), "key == null"), wrap(entry.getValue()));
    }
    public JSONObject(JSONTokener from) throws JSONException {
        Object value = from.nextValue();
        if (!(value instanceof JSONObject)) throw new JSONException("Value " + value + " cannot be converted to JSONObject");
        all.putAll(((JSONObject) value).all);
    }
    public JSONObject(String text) throws JSONException { this(new JSONTokener(text)); }
    public JSONObject(JSONObject from, String[] names) throws JSONException {
        for (String name : names) if (from.opt(name) != null) all.put(name, from.opt(name));
    }

    public int length() { return all.size(); }
    public boolean has(String name) { return all.containsKey(name); }
    public boolean isNull(String name) { return opt(name) == null || opt(name) == NULL; }
    public Iterator<String> keys() { return all.keySet().iterator(); }
    public Set<String> keySet() { return all.keySet(); }
    public JSONArray names() { return all.isEmpty() ? null : new JSONArray(all.keySet()); }
    public Object remove(String name) { return all.remove(name); }

    public JSONObject put(String name, Object value) throws JSONException {
        if (value == null) {
            all.remove(name);
            return this;
        }
        if (value instanceof Number) Values.checked(((Number) value).doubleValue());
        if (name == null) throw new JSONException("Names must be non-null");
        all.put(name, value);
        return this;
    }
    public JSONObject put(String name, boolean value) throws JSONException { return put(name, (Object) value); }
    public JSONObject put(String name, double value) throws JSONException { return put(name, (Object) value); }
    public JSONObject put(String name, int value) throws JSONException { return put(name, (Object) value); }
    public JSONObject put(String name, long value) throws JSONException { return put(name, (Object) value); }
    public JSONObject putOpt(String name, Object value) throws JSONException { return name == null || value == null ? this : put(name, value); }
    /** A second value with the same name makes a list of both. */
    public JSONObject accumulate(String name, Object value) throws JSONException {
        Object known = opt(name);
        if (known == null) return put(name, value);
        JSONArray list = known instanceof JSONArray ? (JSONArray) known : new JSONArray().put(known);
        list.put(value);
        return put(name, list);
    }
    public JSONObject append(String name, Object value) throws JSONException {
        Object known = opt(name);
        if (known != null && !(known instanceof JSONArray)) throw new JSONException("Key " + name + " is not a JSONArray");
        return put(name, (known == null ? new JSONArray() : (JSONArray) known).put(value));
    }

    public Object opt(String name) { return all.get(name); }
    public boolean optBoolean(String name) { return optBoolean(name, false); }
    public boolean optBoolean(String name, boolean fallback) { return or(Values.toBoolean(opt(name)), fallback); }
    public double optDouble(String name) { return optDouble(name, Double.NaN); }
    public double optDouble(String name, double fallback) { return or(Values.toDouble(opt(name)), fallback); }
    public int optInt(String name) { return optInt(name, 0); }
    public int optInt(String name, int fallback) { return or(Values.toInteger(opt(name)), fallback); }
    public long optLong(String name) { return optLong(name, 0); }
    public long optLong(String name, long fallback) { return or(Values.toLong(opt(name)), fallback); }
    public String optString(String name) { return optString(name, ""); }
    public String optString(String name, String fallback) { return or(Values.toText(opt(name)), fallback); }
    public JSONArray optJSONArray(String name) { return opt(name) instanceof JSONArray ? (JSONArray) opt(name) : null; }
    public JSONObject optJSONObject(String name) { return opt(name) instanceof JSONObject ? (JSONObject) opt(name) : null; }
    static <T> T or(T value, T fallback) { return value == null ? fallback : value; }

    public Object get(String name) throws JSONException { return Values.found(opt(name), name); }
    public boolean getBoolean(String name) throws JSONException { return Values.typed(Values.toBoolean(opt(name)), opt(name), name, "boolean"); }
    public double getDouble(String name) throws JSONException { return Values.typed(Values.toDouble(opt(name)), opt(name), name, "double"); }
    public int getInt(String name) throws JSONException { return Values.typed(Values.toInteger(opt(name)), opt(name), name, "int"); }
    public long getLong(String name) throws JSONException {
        return Values.typed(Values.toDouble(opt(name)) == null ? null : Values.toLong(opt(name)), opt(name), name, "long");
    }
    public String getString(String name) throws JSONException { return Values.typed(Values.toText(opt(name)), opt(name), name, "String"); }
    public JSONArray getJSONArray(String name) throws JSONException { return Values.typed(optJSONArray(name), opt(name), name, "JSONArray"); }
    public JSONObject getJSONObject(String name) throws JSONException { return Values.typed(optJSONObject(name), opt(name), name, "JSONObject"); }

    public JSONArray toJSONArray(JSONArray names) throws JSONException {
        if (names == null || names.length() == 0) return null;
        JSONArray values = new JSONArray();
        for (int i = 0; i < names.length(); i++) values.put(opt(names.optString(i, null)));
        return values;
    }

    void write(StringBuilder out, int step, int depth) throws JSONException {
        out.append('{');
        String between = "";
        for (Map.Entry<String, Object> entry : all.entrySet()) {
            out.append(between);
            Values.line(out, step, depth + 1);
            Values.quote(out, entry.getKey());
            out.append(step == 0 ? ":" : ": ");
            Values.write(out, entry.getValue(), step, depth + 1);
            between = ",";
        }
        if (!all.isEmpty()) Values.line(out, step, depth);
        out.append('}');
    }
    public String toString(int spaces) throws JSONException {
        StringBuilder out = new StringBuilder();
        write(out, spaces, 0);
        return out.toString();
    }
    /** Null if there is something in it that JSON cannot say. */
    @Override public String toString() {
        try {
            return toString(0);
        } catch (JSONException impossible) {
            return null;
        }
    }

    public static String numberToString(Number number) throws JSONException {
        if (number == null) throw new JSONException("Number must be non-null");
        return Values.number(number);
    }
    public static String quote(String text) {
        StringBuilder out = new StringBuilder();
        Values.quote(out, text == null ? "" : text);
        return out.toString();
    }
    /** Collections, arrays and maps become those of JSON, and what it has no type for becomes text if it is Java's. */
    public static Object wrap(Object value) {
        if (value == null) return NULL;
        if (value instanceof JSONArray || value instanceof JSONObject || value.equals(NULL) || value instanceof Boolean || value instanceof Number || value instanceof String) return value;
        if (value instanceof Collection) return new JSONArray((Collection<?>) value);
        if (value instanceof Map) return new JSONObject((Map<?, ?>) value);
        if (value.getClass().isArray()) {
            JSONArray list = new JSONArray();
            for (int i = 0; i < Array.getLength(value); i++) list.put(wrap(Array.get(value, i)));
            return list;
        }
        return value instanceof Character || value.getClass().getName().startsWith("java.") ? value.toString() : null;
    }
}
