package org.json;

/** What a value counts as, which is more forgiving than its type. */
final class Values {
    private static final int UNICODE_BELOW = 0x20;
    private static final double LARGEST_WHOLE = 9.007199254740992E15;

    private Values() { }

    static Boolean toBoolean(Object value) {
        if (value instanceof Boolean) return (Boolean) value;
        if (!(value instanceof String)) return null;
        return ((String) value).equalsIgnoreCase("true") ? Boolean.TRUE : ((String) value).equalsIgnoreCase("false") ? Boolean.FALSE : null;
    }
    static Double toDouble(Object value) {
        if (value instanceof Number) return ((Number) value).doubleValue();
        try {
            return value instanceof String ? Double.valueOf((String) value) : null;
        } catch (NumberFormatException other) {
            return null;
        }
    }
    static Integer toInteger(Object value) {
        if (value instanceof Number) return ((Number) value).intValue();
        Double number = toDouble(value);
        return number == null ? null : (Integer) number.intValue();
    }
    static Long toLong(Object value) {
        if (value instanceof Number) return ((Number) value).longValue();
        try {
            return value instanceof String ? Long.valueOf((String) value) : null;
        } catch (NumberFormatException other) {
            return toDouble(value).longValue();
        }
    }
    static String toText(Object value) { return value == null ? null : value.toString(); }

    static double checked(double value) throws JSONException {
        if (Double.isInfinite(value) || Double.isNaN(value)) throw new JSONException("Forbidden numeric value: " + value);
        return value;
    }
    static Object found(Object value, Object name) throws JSONException {
        if (value == null) throw new JSONException("No value for " + name);
        return value;
    }
    static <T> T typed(T converted, Object value, Object name, String type) throws JSONException {
        found(value, name);
        if (converted == null) throw new JSONException("Value " + value + " at " + name + " of type " + value.getClass().getName() + " cannot be converted to " + type);
        return converted;
    }

    static String number(Number number) throws JSONException {
        double value = checked(number.doubleValue());
        if (number instanceof Long || number instanceof Integer || number instanceof Short || number instanceof Byte) return number.toString();
        if (value == 0 && 1 / value < 0) return "-0";
        return value == Math.rint(value) && Math.abs(value) < LARGEST_WHOLE ? Long.toString((long) value) : number.toString();
    }

    static void quote(StringBuilder out, String text) {
        out.append('"');
        for (char letter : text.toCharArray()) {
            switch (letter) {
                case '"': case '\\': case '/': out.append('\\').append(letter); break;
                case '\t': out.append("\\t"); break;
                case '\b': out.append("\\b"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\f': out.append("\\f"); break;
                default:
                    if (letter < UNICODE_BELOW) out.append(String.format("\\u%04x", (int) letter));
                    else out.append(letter);
            }
        }
        out.append('"');
    }

    /** {@code step} is how many spaces each level has, or 0 for one line. */
    static void write(StringBuilder out, Object value, int step, int depth) throws JSONException {
        if (value == null || value == JSONObject.NULL) out.append("null");
        else if (value instanceof JSONObject) ((JSONObject) value).write(out, step, depth);
        else if (value instanceof JSONArray) ((JSONArray) value).write(out, step, depth);
        else if (value instanceof Number) out.append(number((Number) value));
        else if (value instanceof Boolean) out.append(value);
        else quote(out, value.toString());
    }
    static void line(StringBuilder out, int step, int depth) {
        if (step == 0) return;
        out.append('\n');
        for (int i = 0; i < step * depth; i++) out.append(' ');
    }
}
