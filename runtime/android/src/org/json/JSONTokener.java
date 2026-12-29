package org.json;

/** Reads JSON, and what is almost that: comments, single quotes and none at all. */
public class JSONTokener {
    private static final String ENDS = "{}[]/\\:,=;# \t\f";
    private static final int HEX = 16;
    private static final int OCTAL = 8;
    private static final int MOST_LEVELS = 512;

    private final String in;
    private int at;
    private int level;

    public JSONTokener(String text) { in = text != null && text.startsWith("\ufeff") ? text.substring(1) : text; }

    public Object nextValue() throws JSONException {
        int letter = clean();
        switch (letter) {
            case -1: throw syntaxError("End of input");
            case '{': return object();
            case '[': return array();
            case '\'': case '"': return nextString((char) letter);
            default:
                at--;
                return literal();
        }
    }

    /** The next one that says something, or -1. */
    private int clean() throws JSONException {
        while (at < in.length()) {
            char letter = in.charAt(at++);
            if (letter == ' ' || letter == '\t' || letter == '\n' || letter == '\r') continue;
            if (letter == '#') {
                line();
                continue;
            }
            if (letter != '/' || at == in.length()) return letter;
            if (in.charAt(at) == '/') line();
            else if (in.charAt(at) == '*') {
                int end = in.indexOf("*/", at + 1);
                if (end < 0) throw syntaxError("Unterminated comment");
                at = end + 2;
            } else return letter;
        }
        return -1;
    }
    private void line() {
        while (at < in.length() && in.charAt(at) != '\n' && in.charAt(at) != '\r') at++;
    }

    public String nextString(char quote) throws JSONException {
        StringBuilder text = new StringBuilder();
        while (at < in.length()) {
            char letter = in.charAt(at++);
            if (letter == quote) return text.toString();
            if (letter != '\\') {
                text.append(letter);
                continue;
            }
            if (at == in.length()) throw syntaxError("Unterminated escape sequence");
            text.append(escaped());
        }
        throw syntaxError("Unterminated string");
    }
    private char escaped() throws JSONException {
        char letter = in.charAt(at++);
        switch (letter) {
            case 'u':
                if (at + 4 > in.length()) throw syntaxError("Unterminated escape sequence");
                String digits = in.substring(at, at + 4);
                at += 4;
                try {
                    return (char) Integer.parseInt(digits, HEX);
                } catch (NumberFormatException wrong) {
                    throw syntaxError("Invalid escape sequence: " + digits);
                }
            case 't': return '\t';
            case 'b': return '\b';
            case 'n': return '\n';
            case 'r': return '\r';
            case 'f': return '\f';
            default: return letter;
        }
    }

    private String until(String ends) {
        int start = at;
        while (at < in.length() && in.charAt(at) != '\r' && in.charAt(at) != '\n' && ends.indexOf(in.charAt(at)) < 0) at++;
        return in.substring(start, at);
    }
    private Object literal() throws JSONException {
        String text = until(ENDS);
        if (text.isEmpty()) throw syntaxError("Expected literal value");
        if (text.equalsIgnoreCase("null")) return JSONObject.NULL;
        if (text.equalsIgnoreCase("true")) return Boolean.TRUE;
        if (text.equalsIgnoreCase("false")) return Boolean.FALSE;
        if (text.indexOf('.') < 0) {
            boolean hex = text.startsWith("0x") || text.startsWith("0X");
            boolean octal = !hex && text.startsWith("0") && text.length() > 1;
            try {
                long number = Long.parseLong(hex ? text.substring(2) : octal ? text.substring(1) : text, hex ? HEX : octal ? OCTAL : 10);
                if (number == (int) number) return (int) number;
                return number;
            } catch (NumberFormatException other) {
                // It may be a fraction or text.
            }
        }
        try {
            return Double.valueOf(text);
        } catch (NumberFormatException other) {
            return text;
        }
    }

    private void enter() throws JSONException { if (++level > MOST_LEVELS) throw syntaxError("Too many levels"); }
    private JSONObject object() throws JSONException {
        enter();
        JSONObject made = new JSONObject();
        int first = clean();
        if (first == '}') {
            level--;
            return made;
        }
        if (first != -1) at--;
        while (true) {
            Object name = nextValue();
            if (!(name instanceof String)) throw syntaxError(name == JSONObject.NULL ? "Names cannot be null" : "Names must be strings, but " + name + " is of type " + name.getClass().getName());
            int separator = clean();
            if (separator != ':' && separator != '=') throw syntaxError("Expected ':' after " + name);
            if (at < in.length() && in.charAt(at) == '>') at++;
            made.put((String) name, nextValue());
            int next = clean();
            if (next == '}') {
                level--;
                return made;
            }
            if (next != ',' && next != ';') throw syntaxError("Unterminated object");
        }
    }
    private JSONArray array() throws JSONException {
        enter();
        JSONArray made = new JSONArray();
        boolean separated = false;
        while (true) {
            int next = clean();
            if (next == -1) throw syntaxError("Unterminated array");
            if (next == ']') {
                if (separated) made.put(null);
                level--;
                return made;
            }
            if (next == ',' || next == ';') {
                made.put(null);
                separated = true;
                continue;
            }
            at--;
            made.put(nextValue());
            int after = clean();
            if (after == ']') {
                level--;
                return made;
            }
            if (after != ',' && after != ';') throw syntaxError("Unterminated array");
            separated = true;
        }
    }

    public boolean more() { return at < in.length(); }
    public char next() { return at < in.length() ? in.charAt(at++) : '\0'; }
    public char next(char wanted) throws JSONException {
        char found = next();
        if (found != wanted) throw syntaxError("Expected " + wanted + " but was " + found);
        return found;
    }
    public String next(int length) throws JSONException {
        if (at + length > in.length()) throw syntaxError(length + " is out of bounds");
        at += length;
        return in.substring(at - length, at);
    }
    public char nextClean() throws JSONException {
        int found = clean();
        return found == -1 ? '\0' : (char) found;
    }
    public String nextTo(String ends) { return until(ends).trim(); }
    public String nextTo(char end) { return nextTo(String.valueOf(end)); }
    public void skipPast(String text) {
        int found = in.indexOf(text, at);
        at = found < 0 ? in.length() : found + text.length();
    }
    public char skipTo(char wanted) {
        int found = in.indexOf(wanted, at);
        if (found < 0) return '\0';
        at = found;
        return wanted;
    }
    public void back() { if (at > 0) at--; }
    public static int dehexchar(char letter) { return Character.digit(letter, HEX); }
    public JSONException syntaxError(String message) { return new JSONException(message + this); }
    @Override public String toString() { return " at character " + at + " of " + in; }
}
