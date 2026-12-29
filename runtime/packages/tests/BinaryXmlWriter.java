import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** Writes the binary form of XML as Android's tools do. The parts can be changed to make it wrong. */
final class BinaryXmlWriter {
    static final String ANDROID = "http://schemas.android.com/apk/res/android";
    static final String BUNDLE = "http://schemas.android.com/apk/distribution";

    record Attribute(String namespace, String name, int resource, int type, Object value) { }

    static final class Tag {
        final String namespace;
        final String name;
        final List<Attribute> attributes = new ArrayList<>();
        final List<Tag> children = new ArrayList<>();

        Tag(String namespace, String name) {
            this.namespace = namespace;
            this.name = name;
        }
        Tag(String name) { this(null, name); }

        Tag put(String namespace, String attribute, int resource, int type, Object value) {
            attributes.add(new Attribute(namespace, attribute, resource, type, value));
            return this;
        }
        Tag plain(String attribute, String value) { return put(null, attribute, 0, BinaryXml.TYPE_STRING, value); }
        Tag text(String attribute, int resource, String value) { return put(ANDROID, attribute, resource, BinaryXml.TYPE_STRING, value); }
        Tag number(String attribute, int resource, int value) { return put(ANDROID, attribute, resource, BinaryXml.TYPE_DECIMAL, value); }
        Tag flag(String attribute, int resource, boolean value) { return put(ANDROID, attribute, resource, BinaryXml.TYPE_BOOLEAN, value ? -1 : 0); }
        Tag with(Tag... more) {
            children.addAll(List.of(more));
            return this;
        }
    }

    private final boolean utf8;
    /** Those of attributes with a number come first, as the numbers are in the same order. */
    private final List<String> strings = new ArrayList<>();
    private final List<Integer> resources = new ArrayList<>();

    private BinaryXmlWriter(boolean utf8) { this.utf8 = utf8; }

    static byte[] write(Tag root) { return write(root, false); }
    static byte[] write(Tag root, boolean utf8) {
        BinaryXmlWriter writer = new BinaryXmlWriter(utf8);
        writer.number(root);
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        writer.namespace(body, 0x100);
        writer.tag(body, root);
        writer.namespace(body, 0x101);
        byte[] map = writer.map();
        return part(3, 8, join(writer.pool(), map, body.toByteArray()));
    }

    static byte[] join(byte[]... parts) {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        for (byte[] part : parts) all.writeBytes(part);
        return all.toByteArray();
    }
    static ByteBuffer little(int size) { return ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN); }
    static byte[] ints(int... values) {
        ByteBuffer bytes = little(values.length * 4);
        for (int value : values) bytes.putInt(value);
        return bytes.array();
    }
    static byte[] part(int kind, int header, byte[] rest) {
        return join(little(8).putShort((short) kind).putShort((short) header).putInt(8 + rest.length).array(), rest);
    }

    private void number(Tag tag) {
        for (Attribute attribute : tag.attributes) {
            if (attribute.resource == 0 || strings.contains(attribute.name)) continue;
            strings.add(attribute.name);
            resources.add(attribute.resource);
        }
        tag.children.forEach(this::number);
    }
    private int string(String text) {
        if (text == null) return -1;
        // Names with a number are only for the attributes that have it.
        int found = strings.indexOf(text);
        if (found >= 0) return found;
        strings.add(text);
        return strings.size() - 1;
    }
    private int plain(String text) {
        for (int i = resources.size(); i < strings.size(); i++) if (strings.get(i).equals(text)) return i;
        strings.add(text);
        return strings.size() - 1;
    }

    private void namespace(ByteArrayOutputStream to, int kind) { to.writeBytes(part(kind, 16, ints(1, -1, string("android"), string(ANDROID)))); }

    private void tag(ByteArrayOutputStream to, Tag tag) {
        int namespace = string(tag.namespace), name = plain(tag.name);
        ByteBuffer attributes = little(28 + 20 * tag.attributes.size());
        attributes.putInt(1).putInt(-1).putInt(namespace).putInt(name).putShort((short) 20).putShort((short) 20)
                .putShort((short) tag.attributes.size()).putShort((short) 0).putShort((short) 0).putShort((short) 0);
        for (Attribute attribute : tag.attributes) {
            int value = attribute.value instanceof String text ? plain(text) : (Integer) attribute.value;
            attributes.putInt(string(attribute.namespace)).putInt(attribute.resource == 0 ? plain(attribute.name) : string(attribute.name))
                    .putInt(attribute.value instanceof String ? value : -1).putShort((short) 8).put((byte) 0).put((byte) attribute.type).putInt(value);
        }
        to.writeBytes(part(0x102, 16, attributes.array()));
        for (Tag child : tag.children) tag(to, child);
        to.writeBytes(part(0x103, 16, ints(1, -1, namespace, name)));
    }

    private byte[] map() { return resources.isEmpty() ? new byte[0] : part(0x180, 8, ints(resources.stream().mapToInt(id -> id).toArray())); }

    private byte[] pool() {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        int[] offsets = new int[strings.size()];
        for (int i = 0; i < offsets.length; i++) {
            offsets[i] = data.size();
            String text = strings.get(i);
            byte[] bytes = text.getBytes(utf8 ? StandardCharsets.UTF_8 : StandardCharsets.UTF_16LE);
            length(data, text.length());
            if (utf8) length(data, bytes.length);
            data.writeBytes(bytes);
            data.writeBytes(new byte[utf8 ? 1 : 2]);
        }
        while (data.size() % 4 != 0) data.write(0);
        return part(1, 28, join(ints(offsets.length, 0, utf8 ? 0x100 : 0, 28 + 4 * offsets.length, 0), ints(offsets), data.toByteArray()));
    }
    private void length(ByteArrayOutputStream to, int length) {
        int most = utf8 ? 0x7f : 0x7fff, bits = utf8 ? 8 : 16;
        if (length > most) unit(to, length >> bits | most + 1);
        unit(to, length & (1 << bits) - 1);
    }
    private void unit(ByteArrayOutputStream to, int unit) {
        to.write(unit);
        if (!utf8) to.write(unit >> 8);
    }
}
