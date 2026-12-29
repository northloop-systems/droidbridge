package android.text;

import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class TextUtilsTest {
    static void compares() {
        Check.that(TextUtils.isEmpty(null) && TextUtils.isEmpty("") && !TextUtils.isEmpty(" "), "nothing");
        Check.that(TextUtils.equals("ab", new StringBuilder("ab")) && TextUtils.equals(null, null), "the same");
        Check.that(!TextUtils.equals("ab", "ac") && !TextUtils.equals("ab", "a") && !TextUtils.equals(null, ""), "others");
        Check.that(TextUtils.regionMatches("xaby", 1, "ab", 0, 2) && !TextUtils.regionMatches("xa", 1, "ab", 0, 2), "a part");
        Check.fails(IndexOutOfBoundsException.class, "", () -> TextUtils.regionMatches("a", -1, "a", 0, 1));
        Check.that(TextUtils.isDigitsOnly("0129") && !TextUtils.isDigitsOnly("1a"), "digits");
        Check.equal(List.of(3, 0), List.of(TextUtils.getTrimmedLength(" a b\n"), TextUtils.getTrimmedLength("  ")));
    }
    static void takesApartAndPutsTogether() {
        Check.equal("a, 1, null", TextUtils.join(", ", new Object[] {"a", 1, null}));
        Check.equal("", TextUtils.join(", ", List.of()));
        Check.equal(new String[] {"a", "", "b", ""}, TextUtils.split("a,,b,", ","));
        Check.equal(new String[0], TextUtils.split("", ","));
        Check.equal("ab", TextUtils.concat("a", "b").toString());
        Check.equal("&lt;&amp;&#39;&quot;&gt;", TextUtils.htmlEncode("<&'\">"));
        TextUtils.SimpleStringSplitter splitter = new TextUtils.SimpleStringSplitter(',');
        splitter.setString("a,,b,");
        List<String> parts = new ArrayList<>();
        for (String part : splitter) parts.add(part);
        Check.equal(List.of("a", "", "b"), parts);
    }
    static void finds() {
        Check.equal(List.of(1, 3, 1, 3, 3, -1), List.of(TextUtils.indexOf("abcb", 'b'), TextUtils.indexOf("abcb", 'b', 2), TextUtils.indexOf("abcb", "bc"), TextUtils.indexOf("abcb", "b", 2),
                TextUtils.lastIndexOf("abcb", 'b'), TextUtils.indexOf("abcb", 'x')));
        Check.equal("bc", TextUtils.substring("abcd", 1, 3));
    }
}
