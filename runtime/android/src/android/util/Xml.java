package android.util;

import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import org.xml.sax.ContentHandler;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;
import org.xmlpull.v1.XmlPullParser;

public class Xml {
    private Xml() { }

    /** The attributes of the element that the parser is at, also when it moves on. */
    public static AttributeSet asAttributeSet(XmlPullParser parser) {
        if (parser instanceof AttributeSet) return (AttributeSet) parser;
        throw new IllegalArgumentException("only a layout of the app has attributes for a view");
    }

    public static void parse(String text, ContentHandler handler) throws SAXException {
        try {
            parse(new StringReader(text), handler);
        } catch (IOException impossible) {
            throw new AssertionError(impossible);
        }
    }
    public static void parse(Reader in, ContentHandler handler) throws IOException, SAXException {
        try {
            javax.xml.parsers.SAXParserFactory factory = javax.xml.parsers.SAXParserFactory.newInstance();
            factory.setNamespaceAware(true);
            // XML may name other files to include, which Android does not read.
            factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
            factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
            org.xml.sax.XMLReader reader = factory.newSAXParser().getXMLReader();
            reader.setContentHandler(handler);
            reader.parse(new InputSource(in));
        } catch (javax.xml.parsers.ParserConfigurationException missing) {
            throw new SAXException(missing);
        }
    }
}
