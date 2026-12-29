package ddb.runtime;

import android.content.res.XmlResourceParser;
import android.util.TypedValue;
import java.io.InputStream;
import java.io.Reader;
import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.xmlpull.v1.XmlPullParserException;

/** Reads XML in the form that it has in an APK. */
public final class BinaryXml implements XmlResourceParser {
    private static final int STRINGS = 0x0001;
    private static final int XML = 0x0003;
    private static final int RESOURCE_MAP = 0x0180;
    private static final int START_NAMESPACE = 0x0100;
    private static final int END_NAMESPACE = 0x0101;
    private static final int START_ELEMENT = 0x0102;
    private static final int END_ELEMENT = 0x0103;
    private static final int CHARACTERS = 0x0104;
    private static final int HEADER = 8;
    /** Every node has its line and a comment after its header. */
    private static final int NODE_HEADER = 16;
    private static final int UTF8 = 0x100;
    private static final int LONG_UTF8 = 0x80;
    private static final int LONG_UTF16 = 0x8000;

    private static final int TYPE_REFERENCE = 1;
    private static final int TYPE_ATTRIBUTE = 2;
    private static final int TYPE_STRING = 3;
    private static final int TYPE_FLOAT = 4;
    private static final int TYPE_DIMENSION = 5;
    private static final int TYPE_FRACTION = 6;
    private static final int TYPE_FIRST_INT = 0x10;
    private static final int TYPE_HEX = 0x11;
    private static final int TYPE_BOOLEAN = 0x12;
    private static final int TYPE_FIRST_COLOR = 0x1c;
    private static final int TYPE_LAST_INT = 0x1f;
    private static final String[] DIMENSIONS = {"px", "dip", "sp", "pt", "in", "mm"};
    private static final String[] FRACTIONS = {"%", "%p"};
    /** How far the 24 bits of a number are to the left. */
    private static final float[] RADIX = {1f / (1 << 8), 1f / (1 << 15), 1f / (1 << 23), 1f / (1L << 31)};

    private static final class Attribute {
        String namespace, name, raw;
        int resource, type, data;
    }
    /** One start or end of an element, or text. */
    private static final class Event {
        int type, line;
        String namespace, name;
        List<Attribute> attributes = new ArrayList<>();
        /** Pairs of prefix and address, with those of the elements around it. */
        List<String[]> namespaces;
    }

    private final List<Event> events = new ArrayList<>();
    private String[] strings = {};
    private int[] resources = {};
    /** One before the first event is the start of the document. */
    private int at = -1;
    private int depth;

    public BinaryXml(byte[] file) {
        try {
            read(ByteBuffer.wrap(file).order(ByteOrder.LITTLE_ENDIAN));
        } catch (BufferUnderflowException | IndexOutOfBoundsException | IllegalArgumentException wrong) {
            throw new IllegalArgumentException("damaged XML file", wrong);
        }
    }

    private void read(ByteBuffer file) {
        if (file.getShort(0) != XML) throw new IllegalArgumentException("not XML");
        List<String[]> namespaces = new ArrayList<>();
        int position = Short.toUnsignedInt(file.getShort(2));
        while (position + HEADER <= file.limit()) {
            int type = Short.toUnsignedInt(file.getShort(position));
            int size = file.getInt(position + 4);
            if (size < HEADER || size > file.limit() - position) throw new IllegalArgumentException("part of " + size + " bytes");
            ByteBuffer part = file.duplicate().position(position).limit(position + size).slice().order(ByteOrder.LITTLE_ENDIAN);
            if (type == STRINGS) strings = strings(part);
            else if (type == RESOURCE_MAP) resources = map(part);
            else if (type == START_NAMESPACE) {
                namespaces = new ArrayList<>(namespaces);
                namespaces.add(new String[] {text(part.getInt(NODE_HEADER)), text(part.getInt(NODE_HEADER + 4))});
            } else if (type == END_NAMESPACE) namespaces = new ArrayList<>(namespaces.subList(0, namespaces.size() - 1));
            else if (type == START_ELEMENT || type == END_ELEMENT || type == CHARACTERS) events.add(event(type, part, namespaces));
            position += size;
        }
    }

    private Event event(int type, ByteBuffer part, List<String[]> namespaces) {
        Event event = new Event();
        event.line = part.getInt(HEADER);
        event.namespaces = namespaces;
        if (type == CHARACTERS) {
            event.type = TEXT;
            event.name = text(part.getInt(NODE_HEADER));
            return event;
        }
        event.type = type == START_ELEMENT ? START_TAG : END_TAG;
        event.namespace = text(part.getInt(NODE_HEADER));
        event.name = text(part.getInt(NODE_HEADER + 4));
        if (type == END_ELEMENT) return event;
        int first = NODE_HEADER + Short.toUnsignedInt(part.getShort(NODE_HEADER + 8));
        int size = Short.toUnsignedInt(part.getShort(NODE_HEADER + 10));
        int count = Short.toUnsignedInt(part.getShort(NODE_HEADER + 12));
        for (int i = 0; i < count; i++) {
            int from = first + i * size;
            Attribute attribute = new Attribute();
            attribute.namespace = text(part.getInt(from));
            int name = part.getInt(from + 4);
            attribute.name = text(name);
            attribute.resource = name >= 0 && name < resources.length ? resources[name] : 0;
            attribute.raw = text(part.getInt(from + 8));
            attribute.type = Byte.toUnsignedInt(part.get(from + 15));
            attribute.data = part.getInt(from + 16);
            event.attributes.add(attribute);
        }
        return event;
    }

    private static int[] map(ByteBuffer part) {
        int[] all = new int[(part.limit() - HEADER) / 4];
        for (int i = 0; i < all.length; i++) all[i] = part.getInt(HEADER + 4 * i);
        return all;
    }

    private static String[] strings(ByteBuffer part) {
        int count = part.getInt(8);
        boolean utf8 = (part.getInt(16) & UTF8) != 0;
        int start = part.getInt(20);
        int first = Short.toUnsignedInt(part.getShort(2));
        if (count < 0 || count > part.limit() / 4) throw new IllegalArgumentException(count + " strings");
        String[] all = new String[count];
        for (int i = 0; i < count; i++) {
            part.position(start + part.getInt(first + 4 * i));
            all[i] = utf8 ? utf8(part) : utf16(part);
        }
        return all;
    }
    private static String utf8(ByteBuffer part) {
        shortLength(part);
        byte[] text = new byte[shortLength(part)];
        part.get(text);
        return new String(text, StandardCharsets.UTF_8);
    }
    private static int shortLength(ByteBuffer part) {
        int first = Byte.toUnsignedInt(part.get());
        return (first & LONG_UTF8) == 0 ? first : (first & ~LONG_UTF8) << 8 | Byte.toUnsignedInt(part.get());
    }
    private static String utf16(ByteBuffer part) {
        int length = Short.toUnsignedInt(part.getShort());
        if ((length & LONG_UTF16) != 0) length = (length & ~LONG_UTF16) << 16 | Short.toUnsignedInt(part.getShort());
        if (length > part.remaining() / 2) throw new IllegalArgumentException("text of " + length);
        char[] text = new char[length];
        for (int i = 0; i < length; i++) text[i] = part.getChar();
        return new String(text);
    }
    private String text(int index) { return index == -1 ? null : strings[index]; }

    /** Null before the first and after the last. */
    private Event now() { return at >= 0 && at < events.size() ? events.get(at) : null; }
    private Attribute attribute(int index) {
        Event event = now();
        if (event == null || event.type != START_TAG || index < 0 || index >= event.attributes.size())
            throw new IndexOutOfBoundsException("attribute " + index);
        return event.attributes.get(index);
    }
    private int find(String namespace, String name) {
        Event event = now();
        if (event == null) return -1;
        for (int i = 0; i < event.attributes.size(); i++) {
            Attribute each = event.attributes.get(i);
            if (each.name.equals(name) && (namespace == null || namespace.isEmpty() ? each.namespace == null : namespace.equals(each.namespace))) return i;
        }
        return -1;
    }

    @Override public int next() {
        if (now() != null && now().type == END_TAG) depth--;
        if (at < events.size()) at++;
        if (now() != null && now().type == START_TAG) depth++;
        return getEventType();
    }
    @Override public int nextToken() { return next(); }
    @Override public int getEventType() { return at < 0 ? START_DOCUMENT : now() == null ? END_DOCUMENT : now().type; }
    @Override public int nextTag() throws XmlPullParserException {
        int type = next();
        if (type == TEXT && isWhitespace()) type = next();
        if (type != START_TAG && type != END_TAG) throw new XmlPullParserException("expected a tag", this, null);
        return type;
    }
    @Override public String nextText() throws XmlPullParserException {
        if (getEventType() != START_TAG) throw new XmlPullParserException("text is only after a start tag", this, null);
        int type = next();
        if (type == END_TAG) return "";
        String text = getText();
        if (type != TEXT || next() != END_TAG) throw new XmlPullParserException("there is more than text", this, null);
        return text;
    }
    @Override public void require(int type, String namespace, String name) throws XmlPullParserException {
        if (type != getEventType() || namespace != null && !namespace.equals(getNamespace()) || name != null && !name.equals(getName()))
            throw new XmlPullParserException("expected " + TYPES[type], this, null);
    }

    @Override public int getDepth() { return depth; }
    @Override public int getLineNumber() { return now() == null ? -1 : now().line; }
    @Override public int getColumnNumber() { return -1; }
    @Override public String getPositionDescription() { return "Binary XML file line #" + getLineNumber(); }
    @Override public String getText() { return getEventType() == TEXT ? now().name : null; }
    @Override public char[] getTextCharacters(int[] startAndLength) {
        String text = getText();
        if (text == null) return null;
        startAndLength[0] = 0;
        startAndLength[1] = text.length();
        return text.toCharArray();
    }
    @Override public boolean isWhitespace() { return getText() != null && getText().trim().isEmpty(); }
    @Override public boolean isEmptyElementTag() { return getEventType() == START_TAG && at + 1 < events.size() && events.get(at + 1).type == END_TAG; }
    private boolean isTag() { return getEventType() == START_TAG || getEventType() == END_TAG; }
    @Override public String getName() { return isTag() ? now().name : null; }
    @Override public String getNamespace() { return isTag() ? orNone(now().namespace) : null; }
    @Override public String getPrefix() { return isTag() ? prefix(now().namespace) : null; }

    private static String orNone(String namespace) { return namespace == null ? NO_NAMESPACE : namespace; }
    private String prefix(String namespace) {
        for (String[] each : around()) if (each[1].equals(namespace)) return each[0];
        return null;
    }
    private List<String[]> around() { return now() == null ? new ArrayList<>() : now().namespaces; }
    @Override public int getNamespaceCount(int depth) { return around().size(); }
    @Override public String getNamespacePrefix(int position) { return around().get(position)[0]; }
    @Override public String getNamespaceUri(int position) { return around().get(position)[1]; }
    @Override public String getNamespace(String prefix) {
        for (String[] each : around()) if (prefix.equals(each[0])) return each[1];
        return null;
    }

    /** Which attribute of the element this one of Android or the app is, or -1. */
    public int ddbFind(int resource) {
        Event event = now();
        if (event != null) for (int i = 0; i < event.attributes.size(); i++) if (event.attributes.get(i).resource == resource) return i;
        return -1;
    }
    public TypedValue ddbValue(int index) {
        Attribute attribute = attribute(index);
        TypedValue value = new TypedValue();
        value.type = attribute.type;
        value.data = attribute.data;
        if (attribute.type == TYPE_STRING) value.string = text(attribute.data);
        return value;
    }

    @Override public int getAttributeCount() { return getEventType() == START_TAG ? now().attributes.size() : -1; }
    @Override public String getAttributeName(int index) { return attribute(index).name; }
    @Override public String getAttributeNamespace(int index) { return orNone(attribute(index).namespace); }
    @Override public String getAttributePrefix(int index) { return prefix(attribute(index).namespace); }
    @Override public int getAttributeNameResource(int index) { return attribute(index).resource; }
    @Override public String getAttributeType(int index) { return "CDATA"; }
    @Override public boolean isAttributeDefault(int index) { return false; }
    @Override public String getAttributeValue(String namespace, String name) {
        int index = find(namespace, name);
        return index < 0 ? null : getAttributeValue(index);
    }
    @Override public String getAttributeValue(int index) {
        Attribute attribute = attribute(index);
        if (attribute.raw != null) return attribute.raw;
        int data = attribute.data;
        switch (attribute.type) {
            case TYPE_REFERENCE: return "@" + data;
            case TYPE_ATTRIBUTE: return "?" + data;
            case TYPE_STRING: return text(data);
            case TYPE_FLOAT: return String.valueOf(Float.intBitsToFloat(data));
            case TYPE_DIMENSION: return complex(data) + unit(DIMENSIONS, data);
            case TYPE_FRACTION: return complex(data) * 100 + unit(FRACTIONS, data);
            case TYPE_HEX: return "0x" + Integer.toHexString(data);
            case TYPE_BOOLEAN: return data != 0 ? "true" : "false";
            default:
                if (attribute.type >= TYPE_FIRST_COLOR && attribute.type <= TYPE_LAST_INT) return "#" + Integer.toHexString(data);
                return isInt(attribute) ? String.valueOf(data) : null;
        }
    }
    private static float complex(int data) { return (data & 0xffffff00) * RADIX[data >> 4 & 3]; }
    private static String unit(String[] units, int data) { return (data & 15) < units.length ? units[data & 15] : ""; }
    private static boolean isInt(Attribute attribute) { return attribute.type >= TYPE_FIRST_INT && attribute.type <= TYPE_LAST_INT; }

    @Override public int getAttributeListValue(int index, String[] options, int fallback) {
        Attribute attribute = attribute(index);
        if (attribute.type != TYPE_STRING) return attribute.data;
        int found = Arrays.asList(options).indexOf(getAttributeValue(index));
        return found < 0 ? fallback : found;
    }
    @Override public boolean getAttributeBooleanValue(int index, boolean fallback) { return isInt(attribute(index)) ? attribute(index).data != 0 : fallback; }
    @Override public int getAttributeResourceValue(int index, int fallback) { return attribute(index).type == TYPE_REFERENCE ? attribute(index).data : fallback; }
    @Override public int getAttributeIntValue(int index, int fallback) { return isInt(attribute(index)) ? attribute(index).data : fallback; }
    @Override public int getAttributeUnsignedIntValue(int index, int fallback) { return getAttributeIntValue(index, fallback); }
    @Override public float getAttributeFloatValue(int index, float fallback) {
        return attribute(index).type == TYPE_FLOAT ? Float.intBitsToFloat(attribute(index).data) : fallback;
    }

    @Override public int getAttributeListValue(String namespace, String name, String[] options, int fallback) {
        int index = find(namespace, name);
        return index < 0 ? fallback : getAttributeListValue(index, options, fallback);
    }
    @Override public boolean getAttributeBooleanValue(String namespace, String name, boolean fallback) {
        int index = find(namespace, name);
        return index < 0 ? fallback : getAttributeBooleanValue(index, fallback);
    }
    @Override public int getAttributeResourceValue(String namespace, String name, int fallback) {
        int index = find(namespace, name);
        return index < 0 ? fallback : getAttributeResourceValue(index, fallback);
    }
    @Override public int getAttributeIntValue(String namespace, String name, int fallback) {
        int index = find(namespace, name);
        return index < 0 ? fallback : getAttributeIntValue(index, fallback);
    }
    @Override public int getAttributeUnsignedIntValue(String namespace, String name, int fallback) { return getAttributeIntValue(namespace, name, fallback); }
    @Override public float getAttributeFloatValue(String namespace, String name, float fallback) {
        int index = find(namespace, name);
        return index < 0 ? fallback : getAttributeFloatValue(index, fallback);
    }
    @Override public String getIdAttribute() { return getAttributeValue(null, "id"); }
    @Override public String getClassAttribute() { return getAttributeValue(null, "class"); }
    @Override public int getIdAttributeResourceValue(int fallback) { return getAttributeResourceValue(null, "id", fallback); }
    @Override public int getStyleAttribute() { return getAttributeResourceValue(null, "style", 0); }

    @Override public boolean getFeature(String name) { return FEATURE_PROCESS_NAMESPACES.equals(name) || FEATURE_REPORT_NAMESPACE_ATTRIBUTES.equals(name); }
    @Override public Object getProperty(String name) { return null; }
    @Override public String getInputEncoding() { return null; }
    @Override public void setFeature(String name, boolean state) throws XmlPullParserException {
        if (getFeature(name) != state) throw new XmlPullParserException("unsupported feature " + name);
    }
    @Override public void setProperty(String name, Object value) throws XmlPullParserException { throw fixed(); }
    @Override public void setInput(Reader in) throws XmlPullParserException { throw fixed(); }
    @Override public void setInput(InputStream in, String encoding) throws XmlPullParserException { throw fixed(); }
    @Override public void defineEntityReplacementText(String name, String text) throws XmlPullParserException { throw fixed(); }
    private static XmlPullParserException fixed() { return new XmlPullParserException("this reads a file of the app"); }
    @Override public void close() { }
}
