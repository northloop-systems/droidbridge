package ddb.runtime;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Reads the manifest as `aapt2 dump xmltree` prints it. */
final class XmlReport {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android:";
    private static final Pattern ELEMENT = Pattern.compile("E: ([A-Za-z][A-Za-z0-9-]{0,63}) \\(line=[0-9]+\\)");
    private static final Pattern ATTRIBUTE = Pattern.compile("A: ([A-Za-z:/0-9_.-]+)(?:\\(0x[0-9a-fA-F]{8}\\))?=(.{1,4096})");
    private static final Pattern RESOURCE = Pattern.compile("@0x[0-9a-fA-F]{8}");
    private static final Pattern DECIMAL = Pattern.compile("-?[0-9]{1,10}");
    private static final Pattern HEXADECIMAL = Pattern.compile("0x[0-9a-fA-F]{1,8}");
    private static final int MAX_LINE = 4200;
    private static final int MAX_NAMESPACES = 8;
    private static final int MAX_ELEMENTS = 4096;
    private static final int MAX_DEPTH = 9;
    private static final int MAX_ATTRIBUTES = 128;
    private static final int MAX_TEXT = 1024;

    private XmlReport() { }

    static final class Element {
        final String tag;
        final List<Element> children = new ArrayList<>();
        private final Map<String, String> attributes = new LinkedHashMap<>();

        private Element(String tag) { this.tag = tag; }

        /** An attribute of Android, as the report has it, or null. */
        String android(String name) { return attributes.get(ANDROID + name); }
        /** An attribute without a namespace. */
        String plain(String name) { return attributes.get(name); }

        Element only(String wanted) {
            Element found = null;
            for (Element child : children) {
                if (!child.tag.equals(wanted)) continue;
                if (found != null) throw refuse("more than one " + wanted);
                found = child;
            }
            if (found == null) throw refuse("no " + wanted);
            return found;
        }
    }

    /** The outermost element. */
    static Element parse(String report) {
        Element root = null;
        List<Element> open = new ArrayList<>();
        int elements = 0, namespaces = 0;
        for (String line : report.split("\n", -1)) {
            if (line.isEmpty()) continue;
            if (line.length() > MAX_LINE) throw refuse("manifest line too long");
            int spaces = 0;
            while (spaces < line.length() && line.charAt(spaces) == ' ') spaces++;
            String body = line.substring(spaces);
            if (body.startsWith("N: ")) {
                if (root != null || spaces != 0 || ++namespaces > MAX_NAMESPACES) throw refuse("unexpected manifest namespace");
                continue;
            }
            Matcher element = ELEMENT.matcher(body);
            if (element.matches()) {
                // Two spaces for the namespace, and four for each element around this one.
                int depth = (spaces - 2) / 4;
                if (++elements > MAX_ELEMENTS || spaces < 2 || (spaces - 2) % 4 != 0 || depth >= MAX_DEPTH || depth > open.size())
                    throw refuse("manifest too deep, too long or damaged");
                open.subList(depth, open.size()).clear();
                Element next = new Element(element.group(1));
                if (depth > 0) open.get(depth - 1).children.add(next);
                else if (root == null) root = next;
                else throw refuse("more than one outermost element");
                open.add(next);
                continue;
            }
            Matcher attribute = ATTRIBUTE.matcher(body);
            if (!attribute.matches() || open.isEmpty() || spaces != 4 * open.size()) throw refuse("unknown manifest line");
            Element owner = open.get(open.size() - 1);
            if (owner.attributes.size() == MAX_ATTRIBUTES || !owner.children.isEmpty()
                    || owner.attributes.putIfAbsent(attribute.group(1), attribute.group(2)) != null)
                throw refuse("too many, late or repeated manifest attributes");
        }
        if (root == null) throw refuse("empty manifest");
        return root;
    }

    /** What is between the quotes of "TEXT", which the report may repeat as (Raw: "TEXT"). */
    static String text(String raw) {
        if (raw == null || !raw.startsWith("\"")) throw refuse("expected a string in the manifest");
        int end = raw.indexOf('"', 1);
        if (end < 0) throw refuse("unfinished manifest string");
        String text = raw.substring(1, end);
        String rest = raw.substring(end + 1);
        if (text.length() > MAX_TEXT || text.indexOf('\\') >= 0 || text.chars().anyMatch(Character::isISOControl)
                || !(rest.isEmpty() || rest.equals(" (Raw: \"" + text + "\")")))
            throw refuse("unreadable manifest string");
        return text;
    }

    static int number(String raw, int fallback) {
        if (raw == null) return fallback;
        try {
            if (HEXADECIMAL.matcher(raw).matches()) return Integer.parseUnsignedInt(raw.substring(2), 16);
            if (DECIMAL.matcher(raw).matches()) return Integer.parseInt(raw);
        } catch (NumberFormatException large) {
            throw refuse("manifest number too large");
        }
        throw refuse("expected a number in the manifest");
    }

    static boolean isResource(String raw) { return raw.startsWith("@"); }
    static int resource(String raw) {
        if (!RESOURCE.matcher(raw).matches()) throw refuse("expected a resource in the manifest");
        return Integer.parseUnsignedInt(raw.substring(3), 16);
    }

    static IllegalArgumentException refuse(String why) {
        return new IllegalArgumentException("DroidBridge cannot start this app: " + why);
    }
}
