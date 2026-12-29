package ddb.runtime;

import ddb.runtime.XmlReport.Element;
import ddb.testing.Check;
import java.util.List;

final class XmlReportTest {
    private static void refuses(String why, String report) { Check.fails(IllegalArgumentException.class, why, () -> XmlReport.parse(report)); }
    private static final String ROOT = "  E: a (line=1)\n";

    static void readsElementsAndAttributes() {
        Element root = XmlReport.parse("N: x=y\nN: z=w\n" + ROOT + "    A: plain=1\n    A: " + Report.ANDROID + "name(0x01010003)=\"b\"\n"
                + "      E: b (line=2)\n        A: c=2\n          E: deep (line=3)\n      E: b-2 (line=4)\n\n");
        Check.equal("a", root.tag);
        Check.equal("1", root.plain("plain"));
        Check.equal("\"b\"", root.android("name"));
        Check.equal(null, root.android("plain"));
        Check.equal(List.of("b", "b-2"), root.children.stream().map(child -> child.tag).toList());
        Check.equal("deep", root.children.get(0).only("deep").tag);
        Check.fails(IllegalArgumentException.class, "no other", () -> root.only("other"));
        Element twice = XmlReport.parse(ROOT + "      E: b (line=2)\n      E: b (line=2)\n");
        Check.fails(IllegalArgumentException.class, "more than one b", () -> twice.only("b"));
    }

    static void refusesWhatItDoesNotKnow() {
        refuses("empty", "");
        refuses("empty", "N: x=y\n");
        refuses("too long", ROOT + "    A: a=" + "x".repeat(4200) + "\n");
        refuses("namespace", ROOT + "N: x=y\n");
        refuses("namespace", " N: x=y\n");
        refuses("namespace", "N: x=y\n".repeat(9));
        refuses("more than one outermost", ROOT + ROOT);
        refuses("damaged", "E: a (line=1)\n");
        refuses("damaged", ROOT + "     E: b (line=1)\n");
        refuses("damaged", ROOT + "          E: b (line=1)\n");
        refuses("damaged", ROOT + "      E: b (line=1)\n".repeat(4096));
        refuses("unknown manifest line", "    A: a=1\n");
        refuses("unknown manifest line", ROOT + "      A: a=1\n");
        refuses("unknown manifest line", ROOT + "    T: text\n");
        refuses("late or repeated", ROOT + "    A: a=1\n    A: a=1\n");
        // It would belong to the root, which has a child already.
        refuses("unknown manifest line", ROOT + "      E: b (line=1)\n    A: a=1\n");
        StringBuilder many = new StringBuilder(ROOT);
        for (int i = 0; i < 129; i++) many.append("    A: a").append(i).append("=1\n");
        refuses("too many", many.toString());
        StringBuilder deep = new StringBuilder();
        for (int i = 0; i < 10; i++) deep.append(" ".repeat(2 + 4 * i)).append("E: a (line=1)\n");
        refuses("too deep", deep.toString());
    }

    static void readsTexts() {
        Check.equal("", XmlReport.text("\"\""));
        Check.equal("a b", XmlReport.text("\"a b\""));
        Check.equal("a", XmlReport.text("\"a\" (Raw: \"a\")"));
        for (String wrong : new String[] {"1", "\"a", "\"a\\n\"", "\"a\tb\"", "\"a\" (Raw: \"b\")", "\"a\"b\"", "\"" + "x".repeat(1025) + "\""})
            Check.fails(IllegalArgumentException.class, "string", () -> XmlReport.text(wrong));
        Check.fails(IllegalArgumentException.class, "expected a string", () -> XmlReport.text(null));
    }

    static void readsNumbersAndResources() {
        Check.equal(7, XmlReport.number(null, 7));
        Check.equal(-12, XmlReport.number("-12", 7));
        Check.equal(-1, XmlReport.number("0xffffffff", 7));
        for (String wrong : new String[] {"", "x", "1.5", "0x", "\"1\"", "0x123456789"})
            Check.fails(IllegalArgumentException.class, "expected a number", () -> XmlReport.number(wrong, 7));
        Check.fails(IllegalArgumentException.class, "too large", () -> XmlReport.number("9999999999", 7));
        Check.that(XmlReport.isResource("@0x7f010000") && !XmlReport.isResource("1"), "a resource begins with @");
        Check.equal(0x7f010000, XmlReport.resource("@0x7f010000"));
        Check.fails(IllegalArgumentException.class, "expected a resource", () -> XmlReport.resource("@string/a"));
    }
}
