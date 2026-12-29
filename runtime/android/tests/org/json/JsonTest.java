package org.json;

import ddb.testing.Check;
import java.util.List;

final class JsonTest {
    static void readsAndWrites() throws JSONException {
        JSONObject object = new JSONObject("{\"a\": [1, 2.5, \"x\\n\\u0041\", null, true], \"b\": {\"c\": 9999999999}}");
        JSONArray array = object.getJSONArray("a");
        Check.equal(List.of(5, 1, 2.5, "x\nA", true, true), List.of(array.length(), array.getInt(0), array.getDouble(1), array.getString(2), array.isNull(3), array.getBoolean(4)));
        Check.equal(9999999999L, object.getJSONObject("b").getLong("c"));
        Check.equal(object.toString(), new JSONObject(object.toString()).toString());
        Check.equal("{\"q\":\"a\\\"b\\/\"}", new JSONObject().put("q", "a\"b/").toString());
    }
    static void forgivesWhatAndroidForgives() throws JSONException {
        JSONObject object = new JSONObject("\ufeff{a='x' /* no */; b: 0x10, // no\n c: 010 # no\n, d: words}");
        Check.equal(List.of("x", 16, 8, "words"), List.of(object.getString("a"), object.getInt("b"), object.getInt("c"), object.getString("d")));
        Check.equal(3, new JSONArray("[1,,]").length());
    }
    static void missingOnesHaveFallbacks() throws JSONException {
        JSONObject object = new JSONObject("{\"a\": \"5\"}");
        Check.equal(List.of(5, 7, "", "z"), List.of(object.optInt("a"), object.optInt("b", 7), object.optString("b"), object.optString("b", "z")));
        Check.that(object.opt("b") == null && object.optJSONObject("a") == null && !object.has("b"), "nothing there");
        Check.fails(JSONException.class, "No value for b", () -> object.get("b"));
        Check.fails(JSONException.class, "", () -> object.getJSONArray("a"));
    }
    static void saysWhatIsWrong() {
        for (String wrong : new String[] {"", "{", "{a", "{a:", "{a:1", "{a 1}", "{null:1}", "{1:1}", "{a:'x", "{a:'\\", "{a:'\\u00", "{a:'\\uzzzz'}", "{/*", "[1]", "{a:[1}"})
            Check.fails(JSONException.class, "", () -> new JSONObject(wrong));
        Check.fails(JSONException.class, "Too many levels", () -> new JSONArray("[".repeat(100000)));
    }
}
