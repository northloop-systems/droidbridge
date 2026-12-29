import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** Reads the binary form of XML that an APK's manifest has. */
final class BinaryXml {
    static final int TYPE_STRING = 3;
    static final int TYPE_DECIMAL = 0x10;
    static final int TYPE_HEXADECIMAL = 0x11;
    static final int TYPE_BOOLEAN = 0x12;
    private static final int MAX_SIZE = 1024 * 1024;
    private static final int MAX_DEPTH = 64;
    private static final int MAX_NAMESPACES = 32;
    private static final int MAX_ATTRIBUTES = 512;

    private static final int STRINGS = 1;
    private static final int XML = 3;
    private static final int START_NAMESPACE = 0x100;
    private static final int END_NAMESPACE = 0x101;
    private static final int START_ELEMENT = 0x102;
    private static final int END_ELEMENT = 0x103;
    private static final int RESOURCE_MAP = 0x180;
    /** The kind, the header's size and the size of each part. In the parts of an element, the line and the comment follow. */
    private static final int HEADER = 8;
    private static final int NODE_HEADER = 16;
    private static final int NAME_SIZE = 24;
    private static final int ATTRIBUTE_SIZE = 20;

    record Name(String namespace, String local) { }

    /** The number that Android has for the attribute, or 0, and its value. */
    static final class Attribute {
        final Name name;
        final int resource;
        final int type;
        final int data;
        private final Strings strings;

        private Attribute(Name name, int resource, int type, int data, Strings strings) {
            this.name = name;
            this.resource = resource;
            this.type = type;
            this.data = data;
            this.strings = strings;
        }
        String text() throws IOException {
            require(type == TYPE_STRING);
            return strings.get(data);
        }
        int number() throws IOException {
            require(type == TYPE_DECIMAL || type == TYPE_HEXADECIMAL);
            return data;
        }
        boolean flag() throws IOException {
            require(type == TYPE_BOOLEAN);
            return data != 0;
        }
    }

    record Element(Name name, List<Attribute> attributes, List<Element> children) {
        Attribute attribute(Name wanted) {
            for (Attribute attribute : attributes) if (attribute.name.equals(wanted)) return attribute;
            return null;
        }
    }

    private final ByteBuffer document;
    private final ArrayDeque<Element> open = new ArrayDeque<>();
    private final ArrayDeque<Name> namespaces = new ArrayDeque<>();
    private Strings strings;
    private int[] resources;
    private Element root;

    private BinaryXml(byte[] bytes) { document = little(ByteBuffer.wrap(bytes)); }

    private static ByteBuffer little(ByteBuffer buffer) { return buffer.order(ByteOrder.LITTLE_ENDIAN); }
    private static int u16(ByteBuffer data, int at) { return Short.toUnsignedInt(data.getShort(at)); }
    static void require(boolean valid) throws IOException {
        if (!valid) throw new IOException("the APK's manifest is damaged or not supported");
    }

    /** The outermost element. */
    static Element parse(byte[] bytes) throws IOException {
        require(bytes.length >= HEADER && bytes.length <= MAX_SIZE);
        try {
            return new BinaryXml(bytes).read();
        } catch (IndexOutOfBoundsException outside) {
            throw new IOException("the APK's manifest is cut off", outside);
        }
    }

    private Element read() throws IOException {
        int size = document.limit();
        require(u16(document, 0) == XML && u16(document, 2) == HEADER && document.getInt(4) == size);
        for (int at = HEADER; at < size;) {
            require(size - at >= HEADER);
            int kind = u16(document, at), header = u16(document, at + 2), length = document.getInt(at + 4);
            require(header >= HEADER && length >= header && length <= size - at && length % 4 == 0);
            ByteBuffer part = little(document.slice(at, length));
            if (kind == STRINGS) {
                require(strings == null && at == HEADER);
                strings = new Strings(part, header);
            } else {
                require(strings != null && header == (kind == RESOURCE_MAP ? HEADER : NODE_HEADER));
                node(kind, part);
            }
            at += length;
        }
        require(root != null && open.isEmpty() && namespaces.isEmpty());
        return root;
    }

    private void node(int kind, ByteBuffer part) throws IOException {
        switch (kind) {
            case RESOURCE_MAP -> {
                require(resources == null && root == null);
                int count = (part.limit() - HEADER) / 4;
                require(count <= strings.count);
                resources = new int[count];
                for (int i = 0; i < count; i++) resources[i] = part.getInt(HEADER + i * 4);
            }
            case START_NAMESPACE -> {
                require(part.limit() == NAME_SIZE && namespaces.size() < MAX_NAMESPACES);
                namespaces.push(name(part));
            }
            case END_NAMESPACE -> require(part.limit() == NAME_SIZE && !namespaces.isEmpty() && namespaces.pop().equals(name(part)));
            case START_ELEMENT -> {
                Element element = new Element(name(part), attributes(part), new ArrayList<>());
                require(open.size() < MAX_DEPTH);
                if (!open.isEmpty()) open.peek().children.add(element);
                else {
                    require(root == null);
                    root = element;
                }
                open.push(element);
            }
            case END_ELEMENT -> require(part.limit() == NAME_SIZE && !open.isEmpty() && open.pop().name.equals(name(part)));
            // A manifest needs no text between its elements.
            default -> require(false);
        }
    }

    private Name name(ByteBuffer part) throws IOException { return name(part, NODE_HEADER); }
    private Name name(ByteBuffer part, int at) throws IOException {
        int namespace = part.getInt(at);
        return new Name(namespace == -1 ? "" : strings.get(namespace), strings.get(part.getInt(at + 4)));
    }

    private List<Attribute> attributes(ByteBuffer part) throws IOException {
        int start = u16(part, NODE_HEADER + 8), size = u16(part, NODE_HEADER + 10), count = u16(part, NODE_HEADER + 12);
        require(size == ATTRIBUTE_SIZE && start >= 20 && count <= MAX_ATTRIBUTES && NODE_HEADER + start + count * size == part.limit());
        List<Attribute> all = new ArrayList<>();
        Set<Name> names = new HashSet<>();
        for (int at = NODE_HEADER + start; at < part.limit(); at += size) {
            Name name = name(part, at);
            int index = part.getInt(at + 4);
            require(names.add(name) && u16(part, at + 12) == 8 && part.get(at + 14) == 0);
            int resource = resources == null || index >= resources.length ? 0 : resources[index];
            all.add(new Attribute(name, resource, Byte.toUnsignedInt(part.get(at + 15)), part.getInt(at + 16), strings));
        }
        return List.copyOf(all);
    }

    /** All names and texts, which the rest refers to by number. */
    private static final class Strings {
        private static final int HEADER = 28;
        private static final int SORTED = 1;
        private static final int UTF8 = 0x100;
        private static final int MAX_COUNT = 16384;
        private static final int MAX_LENGTH = 32768;

        final int count;
        private final ByteBuffer data;
        private final int start;
        private final boolean utf8;

        Strings(ByteBuffer data, int header) throws IOException {
            require(header == HEADER && data.limit() >= HEADER);
            this.data = data;
            count = data.getInt(8);
            int styles = data.getInt(12), flags = data.getInt(16);
            start = data.getInt(20);
            require(count > 0 && count <= MAX_COUNT && styles == 0 && data.getInt(24) == 0
                    && (flags & ~(SORTED | UTF8)) == 0 && start >= HEADER + count * 4 && start < data.limit());
            for (int i = 0; i < count; i++) {
                int offset = data.getInt(HEADER + i * 4);
                require(offset >= 0 && offset < data.limit() - start);
            }
            utf8 = (flags & UTF8) != 0;
        }

        String get(int index) throws IOException {
            require(index >= 0 && index < count);
            int at = start + data.getInt(HEADER + index * 4);
            int unit = utf8 ? 1 : 2;
            int characters = length(at, unit);
            at += width(at, unit);
            int length = characters * 2;
            if (utf8) {
                length = length(at, unit);
                at += width(at, unit);
            }
            require(characters <= MAX_LENGTH && data.limit() - at >= length + unit);
            require(utf8 ? data.get(at + length) == 0 : data.getShort(at + length) == 0);
            Charset charset = utf8 ? StandardCharsets.UTF_8 : StandardCharsets.UTF_16LE;
            try {
                String text = charset.newDecoder().decode(data.slice(at, length)).toString();
                require(text.length() == characters && text.indexOf(0) < 0);
                return text;
            } catch (CharacterCodingException invalid) {
                throw new IOException("the APK's manifest has invalid text", invalid);
            }
        }

        /** A length takes two units if the highest bit of the first is set. */
        private static int highest(int unit) { return unit == 1 ? 0x80 : 0x8000; }
        private int width(int at, int unit) { return unit(at, unit) < highest(unit) ? unit : 2 * unit; }
        private int length(int at, int unit) {
            int first = unit(at, unit);
            return first < highest(unit) ? first : (first & (highest(unit) - 1)) << (8 * unit) | unit(at + unit, unit);
        }
        private int unit(int at, int unit) { return unit == 1 ? Byte.toUnsignedInt(data.get(at)) : u16(data, at); }
    }
}
