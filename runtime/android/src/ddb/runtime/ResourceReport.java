package ddb.runtime;

import android.content.res.Resources;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Reads the app's resources as `aapt2 dump resources` prints them, in their default form, or if there is none, in the one for the screen that is most like the window. */
final class ResourceReport {
    private static final Pattern RESOURCE = Pattern.compile(
            "    resource 0x([0-9a-fA-F]{8}) ([a-z][a-z0-9_]*)/([A-Za-z_0-9.]+)(?: (?:PUBLIC|WEAK))*");
    private static final Pattern ID = Pattern.compile("0x[0-9a-fA-F]{8}");
    private static final Pattern HEXADECIMAL = Pattern.compile("0x[0-9a-fA-F]{1,8}");
    private static final Pattern DECIMAL = Pattern.compile("-?[0-9]{1,10}");
    private static final Pattern FILE = Pattern.compile("\\(file\\) (\\S+)(?: type=[A-Z0-9_]+)?");
    private static final String DEFAULT = "      () ";
    private static final Pattern FORM = Pattern.compile("      \\(((?:land|[a-z]+dpi|v[0-9]+)(?:-(?:[a-z]+dpi|v[0-9]+))*)\\) (.*)");
    /** What a pixel of the window is like, and then from the best to the worst. */
    private static final List<String> SCREENS = Arrays.asList("mdpi", "nodpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi", "tvdpi", "ldpi", "anydpi");
    private static final int MAX_ENTRIES = 16384;
    private static final int MAX_REFERENCES = 16;
    private static final int MAX_TEXT = 4096;

    private final String packageName;
    private final Map<Integer, Line> byId = new LinkedHashMap<>();
    private final Map<String, Line> byName = new HashMap<>();

    /** One resource, before references to others are followed. */
    private static final class Line {
        final String type;
        final String name;
        String value;
        /** What there is without a default form, and how well it fits. */
        String other;
        int fit = Integer.MAX_VALUE;
        boolean unreadable;

        Line(String type, String name) {
            this.type = type;
            this.name = name;
        }
    }

    private ResourceReport(String packageName) { this.packageName = packageName; }

    static Resources parse(String packageName, String report) {
        if (!report.startsWith("Binary APK\n")) throw refuse("unknown format");
        ResourceReport table = new ResourceReport(packageName);
        table.read(report);
        Map<Integer, Resources.Entry> entries = new LinkedHashMap<>();
        for (Line line : table.byId.values()) if (line.value == null) line.value = line.other;
        table.byId.forEach((id, line) -> entries.put(id, new Resources.Entry(line.type, line.name, table.resolve(line))));
        return new Resources(packageName, entries);
    }

    private void read(String report) {
        boolean own = false, seen = false;
        Line current = null;
        for (String line : report.split("\n", -1)) {
            if (line.startsWith("Package name=")) {
                own = line.equals("Package name=" + packageName + " id=7f");
                if (own && seen) throw refuse("the package is there twice");
                seen |= own;
                current = null;
                continue;
            }
            if (!own) continue;
            Matcher resource = RESOURCE.matcher(line);
            if (resource.matches()) {
                current = add(Integer.parseUnsignedInt(resource.group(1), 16), new Line(resource.group(2), resource.group(3)));
            } else if (line.startsWith("    resource ") || line.startsWith("  type ")) {
                current = null;
            } else if (current != null && line.startsWith(DEFAULT)) {
                if (current.value != null) throw refuse("two default values");
                current.value = line.substring(DEFAULT.length());
            } else if (current != null && FORM.matcher(line).matches()) {
                Matcher form = FORM.matcher(line);
                form.matches();
                int fit = fit(form.group(1));
                if (fit < current.fit) {
                    current.fit = fit;
                    current.other = form.group(2);
                }
            } else if (current != null && !line.isEmpty() && !line.startsWith("      (")) {
                // The rest of a string with several lines, which the report does not mark as such.
                current.unreadable = true;
            }
        }
    }

    private static int fit(String form) {
        for (String part : form.split("-")) if (part.endsWith("dpi")) return SCREENS.contains(part) ? SCREENS.indexOf(part) : SCREENS.size();
        return 0;
    }

    private Line add(int id, Line line) {
        if (byId.size() >= MAX_ENTRIES || byId.putIfAbsent(id, line) != null || byName.putIfAbsent(line.type + "/" + line.name, line) != null)
            throw refuse("too many or repeated resources");
        return line;
    }

    /** The value, or null if it is unknown. */
    private Object resolve(Line start) {
        Line line = start;
        for (int i = 0; i <= MAX_REFERENCES; i++) {
            if (line == null || line.unreadable || line.value == null || !line.type.equals(start.type)) return null;
            if (!line.value.startsWith("@")) return scalar(line.type, line.value);
            String target = line.value.substring(1);
            if (ID.matcher(target).matches()) line = byId.get(Integer.parseUnsignedInt(target.substring(2), 16));
            else line = byName.get(target.startsWith(packageName + ":") ? target.substring(packageName.length() + 1) : target);
        }
        return null;
    }

    private static Object scalar(String type, String raw) {
        Matcher file = FILE.matcher(raw);
        if (file.matches()) return new Resources.PackedFile(file.group(1));
        switch (type) {
            case "bool": return raw.equals("true") ? Boolean.TRUE : raw.equals("false") ? Boolean.FALSE : null;
            case "integer": return integer(raw);
            case "string": return text(raw);
            default: return null;
        }
    }

    private static Integer integer(String raw) {
        try {
            if (HEXADECIMAL.matcher(raw).matches()) return Integer.parseUnsignedInt(raw.substring(2), 16);
            return DECIMAL.matcher(raw).matches() ? Integer.valueOf(raw) : null;
        } catch (NumberFormatException large) {
            return null;
        }
    }

    private static String text(String raw) {
        if (raw.length() < 2 || raw.length() > MAX_TEXT || !raw.startsWith("\"") || !raw.endsWith("\"")) return null;
        String text = raw.substring(1, raw.length() - 1);
        return text.chars().anyMatch(c -> c == '"' || c == '\\' || Character.isISOControl(c)) ? null : text;
    }

    private static IllegalArgumentException refuse(String why) {
        return new IllegalArgumentException("unreadable resources: " + why);
    }
}
