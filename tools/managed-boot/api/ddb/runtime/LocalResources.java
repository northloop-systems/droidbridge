package ddb.runtime;

import android.content.res.Resources;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Indexes only local aapt2 report declarations. Never used to grant startup permissions. */
final class LocalResources {
    private static final Pattern RESOURCE = Pattern.compile(
            "    resource 0x([0-9a-fA-F]{8}) ([a-z][a-z0-9_]*)/([A-Za-z_0-9.]+)(?: (?:PUBLIC|WEAK))*");
    private static final int MAX_ENTRIES = 16384;
    private static final int MAX_REFERENCES = 16;

    private LocalResources() { }

    static Resources fromReport(String packageName, String report) {
        Map<Integer, Raw> byId = new LinkedHashMap<>();
        Map<String, Raw> byName = new HashMap<>();
        boolean local = false, seenLocal = false;
        Raw current = null;
        for (String line : report.split("\n", -1)) {
            if (line.startsWith("Package name=")) {
                local = line.equals("Package name=" + packageName + " id=7f");
                if (local && seenLocal) throw invalid("duplicate local package");
                seenLocal |= local;
                current = null;
                continue;
            }
            if (!local) continue;
            Matcher m = RESOURCE.matcher(line);
            if (m.matches()) {
                int id = Integer.parseUnsignedInt(m.group(1), 16);
                current = new Raw(m.group(2), m.group(3));
                if ((id >>> 24) != 0x7f || byId.size() >= MAX_ENTRIES
                        || byId.putIfAbsent(id, current) != null
                        || byName.putIfAbsent(current.type + "/" + current.name, current) != null)
                    throw invalid("invalid, excessive, or duplicate entry");
            } else if (line.startsWith("    resource ") || line.startsWith("  type ")) {
                current = null;
            } else if (current != null && line.startsWith("      () ")) {
                if (current.value != null) throw invalid("duplicate default entry");
                current.value = line.substring(9);
            } else if (current != null && !line.isEmpty() && !line.startsWith("      (")) {
                // Non-record continuation (for example a line break in a string). AAPT's
                // pretty-print is not a lossless string codec; do not return a partial value.
                current.unsupported = true;
            }
        }
        Map<Integer, Resources.Entry> result = new LinkedHashMap<>();
        byId.forEach((id, raw) -> result.put(id, new Resources.Entry(raw.type, raw.name,
                resolve(raw, byId, byName, packageName))));
        return new Resources(packageName, result);
    }

    private static Object resolve(Raw start, Map<Integer, Raw> byId, Map<String, Raw> byName, String pkg) {
        Raw candidate = start;
        for (int i = 0; i <= MAX_REFERENCES; i++) {
            if (candidate == null || candidate.unsupported || candidate.value == null
                    || !start.type.equals(candidate.type)) return null;
            String raw = candidate.value;
            if (!raw.startsWith("@")) return scalar(candidate.type, raw);
            String key = raw.substring(1);
            if (key.matches("0x[0-9a-fA-F]{8}")) candidate = byId.get(Integer.parseUnsignedInt(key.substring(2), 16));
            else {
                if (key.startsWith(pkg + ":")) key = key.substring(pkg.length() + 1);
                candidate = byName.get(key);
            }
        }
        return null;
    }

    private static Object scalar(String type, String raw) {
        if ("bool".equals(type)) {
            return "true".equals(raw) || "false".equals(raw) ? Boolean.valueOf(raw) : null;
        }
        if ("color".equals(type) && raw.matches("#[0-9a-fA-F]{8}"))
            return Integer.parseUnsignedInt(raw.substring(1), 16);
        if ("integer".equals(type)) {
            try {
                if (raw.matches("0x[0-9a-fA-F]{1,8}")) return Integer.parseUnsignedInt(raw.substring(2), 16);
                if (raw.matches("-?[0-9]{1,10}")) return Integer.valueOf(raw);
            } catch (NumberFormatException ignored) { return null; }
        }
        if ("string".equals(type) && raw.length() >= 2 && raw.length() <= 4096
                && raw.startsWith("\"") && raw.endsWith("\"")
                && raw.substring(1, raw.length() - 1).chars().noneMatch(c -> c == '"' || c == '\\' || Character.isISOControl(c)))
            return raw.substring(1, raw.length() - 1);
        return null;
    }

    private static IllegalArgumentException invalid(String text) {
        return new IllegalArgumentException("unsupported local resource table: " + text);
    }

    private static final class Raw {
        final String type;
        final String name;
        String value;
        boolean unsupported;
        Raw(String type, String name) { this.type = type; this.name = name; }
    }
}
