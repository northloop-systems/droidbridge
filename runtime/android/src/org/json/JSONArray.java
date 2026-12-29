package org.json;

import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;

/** Values one after the other. */
public class JSONArray {
    private final List<Object> all = new ArrayList<>();

    public JSONArray() { }
    public JSONArray(Collection<?> from) { if (from != null) for (Object value : from) all.add(JSONObject.wrap(value)); }
    public JSONArray(JSONTokener from) throws JSONException {
        Object value = from.nextValue();
        if (!(value instanceof JSONArray)) throw new JSONException("Value " + value + " cannot be converted to JSONArray");
        all.addAll(((JSONArray) value).all);
    }
    public JSONArray(String text) throws JSONException { this(new JSONTokener(text)); }
    public JSONArray(Object array) throws JSONException {
        if (!array.getClass().isArray()) throw new JSONException("Not a primitive array: " + array.getClass());
        for (int i = 0; i < Array.getLength(array); i++) all.add(JSONObject.wrap(Array.get(array, i)));
    }

    public int length() { return all.size(); }
    public boolean isNull(int index) { return opt(index) == null || opt(index) == JSONObject.NULL; }
    public Object remove(int index) { return index < 0 || index >= all.size() ? null : all.remove(index); }

    public JSONArray put(Object value) { all.add(value); return this; }
    public JSONArray put(boolean value) { return put((Object) value); }
    public JSONArray put(double value) throws JSONException { return put((Object) Values.checked(value)); }
    public JSONArray put(int value) { return put((Object) value); }
    public JSONArray put(long value) { return put((Object) value); }
    public JSONArray put(int index, Object value) throws JSONException {
        if (value instanceof Number) Values.checked(((Number) value).doubleValue());
        while (all.size() <= index) all.add(null);
        all.set(index, value);
        return this;
    }
    public JSONArray put(int index, boolean value) throws JSONException { return put(index, (Object) value); }
    public JSONArray put(int index, double value) throws JSONException { return put(index, (Object) value); }
    public JSONArray put(int index, int value) throws JSONException { return put(index, (Object) value); }
    public JSONArray put(int index, long value) throws JSONException { return put(index, (Object) value); }

    public Object opt(int index) { return index < 0 || index >= all.size() ? null : all.get(index); }
    public boolean optBoolean(int index) { return optBoolean(index, false); }
    public boolean optBoolean(int index, boolean fallback) { return JSONObject.or(Values.toBoolean(opt(index)), fallback); }
    public double optDouble(int index) { return optDouble(index, Double.NaN); }
    public double optDouble(int index, double fallback) { return JSONObject.or(Values.toDouble(opt(index)), fallback); }
    public int optInt(int index) { return optInt(index, 0); }
    public int optInt(int index, int fallback) { return JSONObject.or(Values.toInteger(opt(index)), fallback); }
    public long optLong(int index) { return optLong(index, 0); }
    public long optLong(int index, long fallback) { return JSONObject.or(Values.toLong(opt(index)), fallback); }
    public String optString(int index) { return optString(index, ""); }
    public String optString(int index, String fallback) { return JSONObject.or(Values.toText(opt(index)), fallback); }
    public JSONArray optJSONArray(int index) { return opt(index) instanceof JSONArray ? (JSONArray) opt(index) : null; }
    public JSONObject optJSONObject(int index) { return opt(index) instanceof JSONObject ? (JSONObject) opt(index) : null; }

    public Object get(int index) throws JSONException {
        if (index < 0 || index >= all.size()) throw new JSONException("Index " + index + " out of range [0.." + all.size() + ")");
        return Values.found(all.get(index), index);
    }
    public boolean getBoolean(int index) throws JSONException { return Values.typed(Values.toBoolean(get(index)), get(index), index, "boolean"); }
    public double getDouble(int index) throws JSONException { return Values.typed(Values.toDouble(get(index)), get(index), index, "double"); }
    public int getInt(int index) throws JSONException { return Values.typed(Values.toInteger(get(index)), get(index), index, "int"); }
    public long getLong(int index) throws JSONException {
        return Values.typed(Values.toDouble(get(index)) == null ? null : Values.toLong(get(index)), get(index), index, "long");
    }
    public String getString(int index) throws JSONException { return Values.typed(Values.toText(get(index)), get(index), index, "String"); }
    public JSONArray getJSONArray(int index) throws JSONException { return Values.typed(optJSONArray(index), get(index), index, "JSONArray"); }
    public JSONObject getJSONObject(int index) throws JSONException { return Values.typed(optJSONObject(index), get(index), index, "JSONObject"); }

    public JSONObject toJSONObject(JSONArray names) throws JSONException {
        int count = names == null ? 0 : Math.min(names.length(), all.size());
        if (count == 0) return null;
        JSONObject made = new JSONObject();
        for (int i = 0; i < count; i++) made.put(names.getString(i), opt(i));
        return made;
    }

    void write(StringBuilder out, int step, int depth) throws JSONException { write(out, ",", step, depth, true); }
    private void write(StringBuilder out, String separator, int step, int depth, boolean brackets) throws JSONException {
        if (brackets) out.append('[');
        String between = "";
        for (Object value : all) {
            out.append(between);
            if (brackets) Values.line(out, step, depth + 1);
            Values.write(out, value, step, depth + 1);
            between = separator;
        }
        if (brackets && !all.isEmpty()) Values.line(out, step, depth);
        if (brackets) out.append(']');
    }
    public String join(String separator) throws JSONException {
        StringBuilder out = new StringBuilder();
        write(out, separator, 0, 0, false);
        return out.toString();
    }
    public String toString(int spaces) throws JSONException {
        StringBuilder out = new StringBuilder();
        write(out, spaces, 0);
        return out.toString();
    }
    @Override public String toString() {
        try {
            return toString(0);
        } catch (JSONException impossible) {
            return null;
        }
    }
    @Override public boolean equals(Object other) { return other instanceof JSONArray && ((JSONArray) other).all.equals(all); }
    @Override public int hashCode() { return all.hashCode(); }
}
