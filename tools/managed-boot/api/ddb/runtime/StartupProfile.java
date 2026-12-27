package ddb.runtime;

import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Resources;
import android.os.Bundle;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Narrow manifest startup profile from pinned aapt2 reports of the same signed APK. */
final class StartupProfile {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android:";
    private static final Pattern ELEMENT = Pattern.compile("E: ([A-Za-z][A-Za-z0-9-]{0,63}) \\(line=[0-9]+\\)");
    private static final Pattern ATTRIBUTE = Pattern.compile("A: ([A-Za-z:/0-9_.-]+)(?:\\(0x[0-9a-fA-F]{8}\\))?=(.{1,4096})");
    private static final Pattern NAME = Pattern.compile("[A-Za-z_$][A-Za-z_$0-9]*(?:\\.[A-Za-z_$][A-Za-z_$0-9]*)*");
    private static final Pattern PACKAGE = Pattern.compile("[A-Za-z_][A-Za-z_0-9]*(?:\\.[A-Za-z_][A-Za-z_0-9]*)+");
    private static final Pattern AUTHORITY = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_.-]*");
    private static final Pattern RESOURCE = Pattern.compile("    resource 0x([0-9a-fA-F]{8}) (string|integer|bool)/[A-Za-z_0-9.]+");
    private static final int MAX_MANIFEST_BYTES = 192 * 1024;
    private static final int MAX_RESOURCES_BYTES = 1024 * 1024;
    private static final int MAX_PROVIDERS = 32;

    final String packageName;
    final String applicationName;
    final String factoryName;
    final String activityName;
    final int requestedOrientation;
    final int minSdk;
    final int targetSdk;
    final Bundle applicationMetadata;
    final Bundle activityMetadata;
    final List<Provider> providers;
    final Set<String> localBoundServices;
    final Map<Integer, String> strings;
    final Resources packageResources;
    final long longVersionCode;
    final String versionName;
    final int labelRes;
    final String literalLabel;
    final boolean unavailableLiteralLabel;

    private StartupProfile(String packageName, String applicationName, String factoryName, String activityName, int requestedOrientation, int minSdk,
            int targetSdk, Bundle metadata, Bundle activityMetadata, List<Provider> providers, Set<String> localBoundServices, Map<Integer, String> strings,
            Resources packageResources, long longVersionCode, String versionName, int labelRes, String literalLabel,
            boolean unavailableLiteralLabel) {
        this.packageName = packageName;
        this.applicationName = applicationName;
        this.factoryName = factoryName;
        this.activityName = activityName;
        this.requestedOrientation = requestedOrientation;
        this.minSdk = minSdk;
        this.targetSdk = targetSdk;
        this.applicationMetadata = metadata;
        this.activityMetadata = activityMetadata;
        this.providers = Collections.unmodifiableList(providers);
        this.localBoundServices = Collections.unmodifiableSet(localBoundServices);
        this.strings = Collections.unmodifiableMap(strings);
        this.packageResources = packageResources;
        this.longVersionCode = longVersionCode;
        this.versionName = versionName;
        this.labelRes = labelRes;
        this.literalLabel = literalLabel;
        this.unavailableLiteralLabel = unavailableLiteralLabel;
    }

    static final class Provider {
        final String name;
        final String authority;
        final int initOrder;
        final Bundle metadata;

        Provider(String name, String authority, int initOrder, Bundle metadata) {
            this.name = name;
            this.authority = authority;
            this.initOrder = initOrder;
            this.metadata = metadata;
        }
    }

    static StartupProfile read(Path manifest, Path resources) throws IOException {
        return parse(report(manifest, MAX_MANIFEST_BYTES), report(resources, MAX_RESOURCES_BYTES));
    }

    private static String report(Path path, int limit) throws IOException {
        try (InputStream src = Files.newInputStream(path)) {
            byte[] data = src.readNBytes(limit + 1);
            if (data.length > limit || src.read() != -1) throw reject("bounded report input");
            return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(data)).toString();
        }
    }

    static StartupProfile parse(String manifest, String resourceReport) {
        Node root = xmlTree(manifest);
        if (!"manifest".equals(root.tag) || root.attributes.containsKey("split")
                || root.optional("sharedUserId") != null) {
            throw reject("expected a standalone base manifest without shared-user process");
        }
        if (root.children.stream().anyMatch(node -> "uses-split".equals(node.tag))
                || meaningfulString(root.optional("requiredSplitTypes")) || meaningfulString(root.optional("splitTypes")))
            throw reject("standalone base cannot require external splits");
        String packageName = requiredQuoted(root.attributes.get("package"));
        if (packageName.length() > 192 || !PACKAGE.matcher(packageName).matches()) throw reject("invalid package name");
        Map<Integer, Object> values = resources(packageName, resourceReport);
        Node sdk = only(root, "uses-sdk");
        int minSdk = optionalInt(sdk.optional("minSdkVersion"), 1);
        int targetSdk = optionalInt(sdk.optional("targetSdkVersion"), minSdk);
        if (minSdk < 1 || targetSdk < minSdk || targetSdk > 1000) throw reject("invalid Android SDK bounds");
        Node app = only(root, "application");
        if (!flag(app.optional("enabled"), true, values)) throw reject("application disabled");
        if (flag(app.optional("isSplitRequired"), false, values)
                || flag(root.optional("isolatedSplits"), false, values))
            throw reject("standalone base cannot require external splits");
        localProcess(app, packageName);
        if (app.optional("classLoader") != null
                || app.optional("zygotePreloadName") != null) throw reject("alternate app classloader or zygote");
        String appName = component(packageName, app.optional("name"), "android.app.Application");
        String factory = component(packageName, app.optional("appComponentFactory"), "android.app.AppComponentFactory");
        if (!"android.app.AppComponentFactory".equals(factory) && targetSdk < 28)
            throw reject("app component factory declared below supported API level");

        String launcher = null;
        Bundle launchMetadata = null;
        int orientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
        List<Provider> providers = new ArrayList<>();
        Set<String> services = new LinkedHashSet<>();
        Set<String> serviceNames = new LinkedHashSet<>();
        Set<String> components = new LinkedHashSet<>();
        Set<String> authorities = new LinkedHashSet<>();
        for (Node child : app.children) {
            if ("activity-alias".equals(child.tag) && isLauncher(child) && flag(child.optional("enabled"), true, values))
                throw reject("launcher aliases not supported");
            if ("activity".equals(child.tag) && isLauncher(child) && flag(child.optional("enabled"), true, values)) {
                if (launcher != null) throw reject("more than one enabled MAIN/LAUNCHER Activity");
                String exported = child.optional("exported");
                if (exported == null && targetSdk >= 31) throw reject("launcher requires explicit exported attribute");
                if (!flag(exported, true, values) || child.optional("permission") != null
                        || app.optional("permission") != null)
                    throw reject("launcher lacks local front-door access");
                localProcess(child, packageName);
                launcher = component(packageName, child.optional("name"), null);
                launchMetadata = metadata(child, values);
                orientation = optionalInt(child.optional("screenOrientation"), ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
                if (orientation < ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED || orientation > ActivityInfo.SCREEN_ORIENTATION_LOCKED)
                    throw reject("unsupported screenOrientation value");
            }
            if ("service".equals(child.tag)) {
                String name = component(packageName, child.optional("name"), null);
                if (serviceNames.size() == 32 || !serviceNames.add(name)) throw reject("duplicate or excessive service declarations");
                // Only explicitly local, unprivileged, non-exported bound services without filters.
                String process = child.optional("process");
                if (flag(child.optional("enabled"), true, values) && !flag(child.optional("exported"), false, values)
                        && (process == null || packageName.equals(requiredQuoted(process)))
                        && child.children.isEmpty() && app.optional("permission") == null && child.optional("permission") == null
                        && !flag(child.optional("isolatedProcess"), false, values) && !flag(child.optional("externalService"), false, values)
                        && !flag(child.optional("singleUser"), false, values) && !flag(child.optional("directBootAware"), false, values)
                        && child.optional("foregroundServiceType") == null) services.add(name);
                continue;
            }
            if (!"provider".equals(child.tag)) continue;
            if (!flag(child.optional("enabled"), true, values)) continue;
            if (providers.size() == MAX_PROVIDERS) throw reject("provider count budget");
            localProcess(child, packageName);
            if (flag(child.optional("exported"), targetSdk < 17, values)
                    || flag(child.optional("multiprocess"), false, values)
                    || flag(child.optional("singleUser"), false, values)
                    || flag(child.optional("grantUriPermissions"), false, values)
                    || child.optional("permission") != null || app.optional("permission") != null
                    || child.optional("readPermission") != null || child.optional("writePermission") != null) {
                throw reject("exported, remote, permissioned or URI-granting provider");
            }
            for (Node entry : child.children) if (!"meta-data".equals(entry.tag))
                throw reject("unsupported provider declaration");
            String name = component(packageName, child.optional("name"), null);
            if (!components.add(name)) throw reject("duplicate provider component");
            String authority = requiredQuoted(child.optional("authorities"));
            String[] names = authority.split(";", -1);
            if (authority.length() > 512 || names.length > 16) throw reject("provider authority budget");
            for (String alias : names)
                if (!AUTHORITY.matcher(alias).matches() || !authorities.add(alias))
                    throw reject("invalid or duplicate provider authority");
            providers.add(new Provider(name, authority, optionalInt(child.optional("initOrder"), 0), metadata(child, values)));
        }
        if (launcher == null) throw reject("missing enabled MAIN/LAUNCHER Activity");
        // Stable declaration order only breaks ties; Android guarantees descending initOrder.
        providers.sort(Comparator.comparingInt((Provider p) -> p.initOrder).reversed());
        Map<Integer, String> strings = new LinkedHashMap<>();
        values.forEach((id, value) -> { if (value instanceof String) strings.put(id, (String) value); });
        long versionCode = Integer.toUnsignedLong(optionalInt(root.optional("versionCode"), 0));
        int major = optionalInt(root.optional("versionCodeMajor"), 0);
        if (major < 0) throw reject("negative major version code");
        Resources packageResources = LocalResources.fromReport(packageName, resourceReport);
        String versionName = optionalDisplayString(packageResources, root.optional("versionName"));
        String label = app.optional("label");
        int labelRes = 0;
        String literalLabel = null;
        boolean unavailableLiteralLabel = false;
        if (label != null) {
            try {
                if (label.startsWith("@")) labelRes = resourceId(label);
                else literalLabel = requiredQuoted(label);
            } catch (IllegalArgumentException unsupported) {
                unavailableLiteralLabel = true;
            }
        }
        return new StartupProfile(packageName, appName, factory, launcher, orientation, minSdk, targetSdk, metadata(app, values), launchMetadata,
                providers, services, strings, packageResources, (long) major << 32 | versionCode, versionName, labelRes, literalLabel,
                unavailableLiteralLabel);
    }

    // Display-only values are not authority for package identity/admission. Omit
    // an unavailable version name rather than replacing it with invented text.
    private static String optionalDisplayString(Resources resources, String raw) {
        if (raw == null) return null;
        try {
            return raw.startsWith("@") ? resources.getString(resourceId(raw)) : requiredQuoted(raw);
        } catch (IllegalArgumentException | Resources.NotFoundException unsupported) {
            return null;
        }
    }

    private static boolean isLauncher(Node candidate) {
        for (Node filter : candidate.children) {
            if (!"intent-filter".equals(filter.tag)) continue;
            boolean main = false, launcher = false, requiresDataOrMime = false;
            for (Node rule : filter.children) {
                String name = rule.optional("name");
                requiresDataOrMime |= "data".equals(rule.tag);
                if ("action".equals(rule.tag) && name != null)
                    main |= Intent.ACTION_MAIN.equals(requiredQuoted(name));
                if ("category".equals(rule.tag) && name != null)
                    launcher |= Intent.CATEGORY_LAUNCHER.equals(requiredQuoted(name));
            }
            if (main && launcher) {
                if (requiresDataOrMime) throw reject("launcher filter requires data");
                return true;
            }
        }
        return false;
    }

    private static void localProcess(Node node, String pkg) {
        String process = node.optional("process");
        if (process != null && !pkg.equals(requiredQuoted(process))) throw reject("nonlocal component process");
    }

    private static String component(String pkg, String value, String fallback) {
        if (value == null) {
            if (fallback != null) return fallback;
            throw reject("missing component name");
        }
        String name = requiredQuoted(value);
        if (name.startsWith(".")) name = pkg + name;
        else if (!name.contains(".")) name = pkg + "." + name;
        if (name.length() > 240 || !NAME.matcher(name).matches()) throw reject("invalid component class");
        return name;
    }

    private static Bundle metadata(Node owner, Map<Integer, Object> values) {
        Bundle result = new Bundle();
        for (Node child : owner.children) {
            if (!"meta-data".equals(child.tag)) continue;
            String key = requiredQuoted(child.optional("name"));
            String val = child.optional("value"), ref = child.optional("resource");
            if (key.isEmpty() || key.length() > 240 || result.size() == 128 || result.containsKey(key)
                    || (val == null) == (ref == null) || !child.children.isEmpty())
                throw reject("incomplete, duplicate or excessive metadata");
            Object value;
            if (ref != null) value = resourceId(ref);
            else if (val.startsWith("@")) value = values.get(resourceId(val));
            else if (val.startsWith("\"")) value = requiredQuoted(val);
            else if ("true".equals(val) || "false".equals(val)) value = Boolean.valueOf(val);
            else value = optionalInt(val, 0);
            if (value instanceof Integer) result.putInt(key, (Integer) value);
            else if (value instanceof Boolean) result.putBoolean(key, (Boolean) value);
            else if (value instanceof String) result.putString(key, (String) value);
            else throw reject("manifest metadata references unsupported resource");
        }
        return result;
    }

    private static int optionalInt(String raw, int value) {
        if (raw == null) return value;
        try {
            if (raw.matches("0x[0-9a-fA-F]{1,8}")) return Integer.parseUnsignedInt(raw.substring(2), 16);
            if (raw.matches("-?[0-9]{1,10}")) return Integer.parseInt(raw);
        } catch (NumberFormatException error) {
            throw reject("manifest typed integer overflow");
        }
        throw reject("expected Android integer");
    }

    private static boolean flag(String raw, boolean fallback, Map<Integer, Object> values) {
        if (raw == null) return fallback;
        if ("true".equals(raw) || "false".equals(raw)) return Boolean.parseBoolean(raw);
        if (raw.startsWith("@")) {
            Object value = values.get(resourceId(raw));
            if (value instanceof Boolean) return (Boolean) value;
        }
        throw reject("unsupported Android boolean resource");
    }

    private static int resourceId(String raw) {
        if (!raw.matches("@0x[0-9a-fA-F]{8}")) throw reject("expected packed Android resource identifier");
        return Integer.parseUnsignedInt(raw.substring(3), 16);
    }

    private static boolean meaningfulString(String raw) {
        return raw != null && !requiredQuoted(raw).isEmpty();
    }

    private static String requiredQuoted(String raw) {
        if (raw == null || raw.length() < 2 || raw.charAt(0) != '"') throw reject("expected manifest string");
        int end = raw.indexOf('"', 1);
        if (end < 0) throw reject("unclosed manifest string");
        String value = raw.substring(1, end);
        if (value.length() > 1024 || value.indexOf('\\') >= 0 || value.chars().anyMatch(Character::isISOControl)
                || (end + 1 != raw.length() && !raw.substring(end + 1).equals(" (Raw: \"" + value + "\")"))) {
            throw reject("string syntax outside admitted aapt2 report subset");
        }
        return value;
    }

    private static Map<Integer, Object> resources(String pkg, String report) {
        if (report.length() > MAX_RESOURCES_BYTES || !report.startsWith("Binary APK\n")) throw reject("resource report header");
        Map<Integer, Object> values = new LinkedHashMap<>();
        boolean local = false;
        Integer id = null;
        String kind = null;
        for (String line : report.split("\n", -1)) {
            if (line.startsWith("Package name=")) {
                local = line.equals("Package name=" + pkg + " id=7f");
                id = null;
                continue;
            }
            if (!local) continue;
            Matcher match = RESOURCE.matcher(line);
            if (match.matches()) {
                id = Integer.parseUnsignedInt(match.group(1), 16);
                if ((id >>> 24) != 0x7f) throw reject("invalid app resource ID");
                kind = match.group(2);
                continue;
            }
            if (line.startsWith("    resource ") || line.startsWith("  type ")) {
                id = null;
                continue;
            }
            if (id == null || !line.startsWith("      () ")) continue;
            String raw = line.substring(9);
            Object value;
            // Configuration qualifiers, styles, arrays and string escapes are not resolved here.
            if ("string".equals(kind)) {
                try { value = requiredQuoted(raw); }
                catch (IllegalArgumentException unsupported) { continue; }
            } else if ("bool".equals(kind) && ("true".equals(raw) || "false".equals(raw))) {
                value = Boolean.valueOf(raw);
            } else if ("integer".equals(kind) && !raw.startsWith("@")) {
                value = optionalInt(raw, 0);
            } else continue;
            if (values.putIfAbsent(id, value) != null) throw reject("duplicate default resource value");
        }
        return values;
    }

    private static Node only(Node parent, String tag) {
        Node result = null;
        for (Node child : parent.children)
            if (tag.equals(child.tag)) {
                if (result != null) throw reject("duplicate " + tag + " element");
                result = child;
            }
        if (result == null) throw reject("missing " + tag + " element");
        return result;
    }

    private static Node xmlTree(String text) {
        if (text.length() > MAX_MANIFEST_BYTES) throw reject("manifest report exceeds budget");
        List<Node> stack = new ArrayList<>();
        Node root = null;
        int elementCount = 0, namespaceLines = 0;
        for (String line : text.split("\n", -1)) {
            if (line.isEmpty()) continue;
            if (line.length() > 4200) throw reject("manifest report line too large");
            int spaces = 0;
            while (spaces < line.length() && line.charAt(spaces) == ' ') spaces++;
            String body = line.substring(spaces);
            if (body.startsWith("N: ")) {
                if (root != null || ++namespaceLines > 8 || spaces != 0) throw reject("unexpected namespace report");
                continue;
            }
            Matcher element = ELEMENT.matcher(body);
            if (element.matches()) {
                if (++elementCount > 4096 || spaces > 34 || spaces < 2 || (spaces-2)%4 != 0)
                    throw reject("manifest tree depth or size");
                int level = (spaces-2)/4;
                if (level > stack.size()) throw reject("manifest element jumps level");
                while (stack.size() > level) stack.remove(stack.size()-1);
                Node node = new Node(element.group(1));
                if (level == 0) {
                    if (root != null) throw reject("duplicate manifest root");
                    root = node;
                } else stack.get(level-1).children.add(node);
                stack.add(node);
                continue;
            }
            Matcher attribute = ATTRIBUTE.matcher(body);
            if (!attribute.matches() || stack.isEmpty() || spaces != 4*stack.size())
                throw reject("unexpected manifest tree syntax");
            Node node = stack.get(stack.size()-1);
            if (node.attributes.size() == 128 || !node.children.isEmpty()
                    || node.attributes.putIfAbsent(attribute.group(1), attribute.group(2)) != null)
                throw reject("ambiguous or excessive manifest attributes");
        }
        if (root == null) throw reject("empty manifest report");
        return root;
    }

    private static final class Node {
        final String tag;
        final Map<String, String> attributes = new LinkedHashMap<>();
        final List<Node> children = new ArrayList<>();
        Node(String tag) { this.tag = tag; }
        String optional(String name) { return attributes.get(ANDROID + name); }
    }

    private static IllegalArgumentException reject(String stage) {
        return new IllegalArgumentException("unsupported managed startup profile: " + stage);
    }
}
