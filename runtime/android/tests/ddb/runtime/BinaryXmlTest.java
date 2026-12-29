package ddb.runtime;

import android.content.res.XmlResourceParser;
import android.util.TypedValue;
import ddb.testing.Check;
import java.util.Arrays;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

import static ddb.runtime.XmlFile.element;

final class BinaryXmlTest {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";

    static void readsBothKindsOfText() throws Exception {
        String longer = "\u00e4\u20ac".repeat(100);
        XmlFile file = element("outer", " ", element("inner", "text")).with(0x01010003, longer).plain("count", TypedValue.TYPE_INT_DEC, 5).plain("class", "a.B");
        for (boolean utf8 : new boolean[] {false, true}) {
            BinaryXml xml = new BinaryXml(file.bytes(utf8));
            Check.equal(List.of(XmlPullParser.START_DOCUMENT, 0), List.of(xml.getEventType(), xml.getDepth()));
            Check.equal(XmlPullParser.START_TAG, xml.next());
            Check.equal(List.of("outer", "", 1, 2, 3), List.of(xml.getName(), xml.getNamespace(), xml.getDepth(), xml.getLineNumber(), xml.getAttributeCount()));
            Check.equal(longer, xml.getAttributeValue(ANDROID, "a1010003"));
            Check.equal(null, xml.getAttributeValue(null, "a1010003"));
            Check.equal(List.of(0x01010003, 0, 5, 9, "a.B"), List.of(xml.getAttributeNameResource(0), xml.getAttributeNameResource(1),
                    xml.getAttributeIntValue(null, "count", 9), xml.getAttributeIntValue(null, "none", 9), xml.getClassAttribute()));
            Check.equal(XmlPullParser.TEXT, xml.next());
            Check.that(xml.isWhitespace() && xml.getName() == null, "only a space");
            Check.equal(XmlPullParser.START_TAG, xml.nextTag());
            Check.equal(2, xml.getDepth());
            Check.equal("text", xml.nextText());
            Check.equal(List.of(XmlPullParser.END_TAG, "inner"), List.of(xml.getEventType(), xml.getName()));
            Check.equal(XmlPullParser.END_TAG, xml.nextTag());
            Check.equal(List.of(XmlPullParser.END_DOCUMENT, XmlPullParser.END_DOCUMENT, 0), List.of(xml.next(), xml.next(), xml.getDepth()));
        }
    }

    static void saysWhatIsNotAsExpected() {
        XmlResourceParser xml = new BinaryXml(element("a", "text", element("b")).bytes());
        Check.fails(IndexOutOfBoundsException.class, "attribute 0", () -> xml.getAttributeValue(0));
        Check.fails(XmlPullParserException.class, "after a start tag", xml::nextText);
        Check.fails(XmlPullParserException.class, "expected", () -> xml.require(XmlPullParser.START_TAG, null, "a"));
        Check.fails(XmlPullParserException.class, "more than text", () -> { xml.next(); xml.nextText(); });
    }

    static void refusesWhatIsDamaged() {
        byte[] whole = element("a", element("b").with(1, "x")).bytes();
        Check.fails(IllegalArgumentException.class, "damaged", () -> new BinaryXml(new byte[0]));
        Check.fails(IllegalArgumentException.class, "damaged", () -> new BinaryXml("<a/>".getBytes()));
        // Whatever is wrong, it either still reads or says so.
        for (int at = 0; at < whole.length; at++) {
            for (int value : new int[] {0, 0x7f, 0xff}) {
                byte[] broken = whole.clone();
                broken[at] = (byte) value;
                attempt(broken);
            }
            attempt(Arrays.copyOf(whole, at));
        }
    }
    private static void attempt(byte[] file) {
        try {
            new BinaryXml(file);
        } catch (IllegalArgumentException damaged) {
            Check.that(damaged.getMessage().contains("damaged"), "it says so");
        }
    }
}
