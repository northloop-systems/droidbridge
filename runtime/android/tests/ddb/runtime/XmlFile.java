package ddb.runtime;

import android.util.TypedValue;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Writes XML in the form that it has in an APK. */
public final class XmlFile {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";
    private record Attribute(int resource, String name, int type, int data, String text) { }
    private final String name;
    private final List<Attribute> attributes = new ArrayList<>();
    private final List<Object> inside = new ArrayList<>();

    private XmlFile(String name) { this.name = name; }
    public static XmlFile element(String name, Object... inside) {
        XmlFile made = new XmlFile(name);
        made.inside.addAll(Arrays.asList(inside));
        return made;
    }

    /** One of Android's attributes. */
    public XmlFile with(int resource, int type, int data) { attributes.add(new Attribute(resource, "a" + Integer.toHexString(resource), type, data, null)); return this; }
    public XmlFile with(int resource, String text) { attributes.add(new Attribute(resource, "a" + Integer.toHexString(resource), TypedValue.TYPE_STRING, 0, text)); return this; }
    /** One without a namespace. */
    public XmlFile plain(String key, int type, int data) { attributes.add(new Attribute(0, key, type, data, null)); return this; }
    public XmlFile plain(String key, String text) { attributes.add(new Attribute(0, key, TypedValue.TYPE_STRING, 0, text)); return this; }

    /** So many pixels, as a value of an attribute. */
    public static int pixels(int count) { return count << 8 | TypedValue.COMPLEX_UNIT_PX; }

    public byte[] bytes() { return bytes(false); }
    public byte[] bytes(boolean utf8) {
        List<String> strings = new ArrayList<>();
        List<Integer> resources = new ArrayList<>();
        named(strings, resources);
        ByteArrayOutputStream nodes = new ByteArrayOutputStream();
        node(nodes, 0x100, 1, index(strings, "android"), index(strings, ANDROID));
        write(nodes, strings, resources, 2);
        node(nodes, 0x101, 9, index(strings, "android"), index(strings, ANDROID));
        ByteBuffer map = buffer(8 + 4 * resources.size()).putShort((short) 0x180).putShort((short) 8).putInt(8 + 4 * resources.size());
        resources.forEach(map::putInt);
        byte[] pool = pool(strings, utf8);
        int size = 8 + pool.length + map.capacity() + nodes.size();
        return buffer(size).putShort((short) 3).putShort((short) 8).putInt(size).put(pool).put(map.array()).put(nodes.toByteArray()).array();
    }

    /** The names of Android's attributes come first, in the order of the resources that they are. */
    private void named(List<String> strings, List<Integer> resources) {
        for (Attribute each : attributes) if (each.resource != 0 && !resources.contains(each.resource)) {
            resources.add(each.resource);
            strings.add(each.name);
        }
        for (Object each : inside) if (each instanceof XmlFile child) child.named(strings, resources);
    }
    private static int index(List<String> strings, String text) {
        if (!strings.contains(text)) strings.add(text);
        return strings.indexOf(text);
    }
    private static ByteBuffer buffer(int size) { return ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN); }
    private static void node(ByteArrayOutputStream out, int type, int line, int... values) {
        ByteBuffer made = buffer(16 + 4 * values.length).putShort((short) type).putShort((short) 16).putInt(16 + 4 * values.length).putInt(line).putInt(-1);
        for (int each : values) made.putInt(each);
        out.writeBytes(made.array());
    }

    private int write(ByteArrayOutputStream out, List<String> strings, List<Integer> resources, int start) {
        int line = start;
        int[] values = new int[5 + 5 * attributes.size()];
        values[0] = -1;
        values[1] = index(strings, name);
        values[2] = 20 | 20 << 16;
        values[3] = attributes.size();
        for (int i = 0; i < attributes.size(); i++) {
            Attribute each = attributes.get(i);
            int text = each.text == null ? -1 : index(strings, each.text);
            int from = 5 + 5 * i;
            values[from] = each.resource == 0 ? -1 : index(strings, ANDROID);
            values[from + 1] = each.resource == 0 ? plainName(strings, resources, each.name) : resources.indexOf(each.resource);
            values[from + 2] = text;
            values[from + 3] = 8 | each.type << 24;
            values[from + 4] = each.text == null ? each.data : text;
        }
        node(out, 0x102, line, values);
        for (Object each : inside) {
            if (each instanceof XmlFile child) line = child.write(out, strings, resources, line + 1);
            else node(out, 0x104, line, index(strings, (String) each), 8, 0);
        }
        node(out, 0x103, line, -1, index(strings, name));
        return line;
    }
    private static int plainName(List<String> strings, List<Integer> resources, String name) {
        int at = strings.subList(resources.size(), strings.size()).indexOf(name);
        if (at >= 0) return resources.size() + at;
        strings.add(name);
        return strings.size() - 1;
    }

    private static byte[] pool(List<String> strings, boolean utf8) {
        ByteArrayOutputStream texts = new ByteArrayOutputStream();
        int[] starts = new int[strings.size()];
        for (int i = 0; i < starts.length; i++) {
            starts[i] = texts.size();
            String text = strings.get(i);
            byte[] bytes = text.getBytes(utf8 ? StandardCharsets.UTF_8 : StandardCharsets.UTF_16LE);
            if (utf8) {
                length(texts, text.length());
                length(texts, bytes.length);
            } else texts.writeBytes(buffer(2).putShort((short) text.length()).array());
            texts.writeBytes(bytes);
            texts.writeBytes(new byte[utf8 ? 1 : 2]);
        }
        while (texts.size() % 4 != 0) texts.write(0);
        int first = 28 + 4 * starts.length, size = first + texts.size();
        ByteBuffer pool = buffer(size).putShort((short) 1).putShort((short) 28).putInt(size).putInt(starts.length).putInt(0).putInt(utf8 ? 0x100 : 0).putInt(first).putInt(0);
        for (int each : starts) pool.putInt(each);
        return pool.put(texts.toByteArray()).array();
    }
    private static void length(ByteArrayOutputStream out, int length) {
        if (length > 0x7f) out.write(0x80 | length >> 8);
        out.write(length);
    }
}
