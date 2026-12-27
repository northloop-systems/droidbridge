import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/** Identity-only subset of the signed Android binary XML manifest. No resources or DEX run here. */
final class InstallIdentity {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";
    private static final Pattern PACKAGE = Pattern.compile("[A-Za-z][A-Za-z0-9_]*(?:\\.[A-Za-z][A-Za-z0-9_]*)+");
    private static final Pattern SPLIT = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}");
    private static final Set<String> ABIS = Set.of("arm64-v8a", "armeabi-v7a", "riscv64", "x86", "x86_64");
    private static final Set<String> ROOT_KEYS = Set.of("package", "split", "configForSplit",
            "versionCode", "versionCodeMajor", "isFeatureSplit", "isSplitRequired",
            "splitTypes", "requiredSplitTypes");
    // Public Android framework IDs from AOSP core/res/res/values/public-final.xml.
    private static final Map<String, Integer> PUBLIC_ID = Map.of("name", 0x01010003,
            "versionCode", 0x0101021b, "versionCodeMajor", 0x01010576,
            "isFeatureSplit", 0x0101055b, "isSplitRequired", 0x01010591,
            "requiredSplitTypes", 0x0101064e, "splitTypes", 0x0101064f);
    private static final Set<String> UNQUALIFIED = Set.of("package", "split", "configForSplit");

    record Member(String pkg, int version, int major, String split, String config, String uses,
                  boolean feature, boolean splitRequired, Set<String> requiredTypes,
                  Set<String> types, Set<String> abis, boolean installTimeAssets) {
        boolean assetRole() {
            return !split.isEmpty() && (!feature || installTimeAssets)
                    && config.isEmpty() && uses.isEmpty() && abis.isEmpty();
        }
    }
    private record QName(String ns, String local) {}
    private record Value(int type, int data) {}

    static void verify(List<Member> members, String expectedPackage, String selectedAbi) throws IOException {
        checked(PACKAGE.matcher(expectedPackage).matches() && (selectedAbi.isEmpty() || ABIS.contains(selectedAbi)));
        checked(!members.isEmpty() && members.size() <= 8);
        Map<String, Member> byId = new HashMap<>();
        Set<String> abis = new HashSet<>();
        for (Member item : members) {
            checked(expectedPackage.equals(item.pkg) && byId.putIfAbsent(item.split, item) == null);
            abis.addAll(item.abis);
        }
        Member base = byId.get("");
        checked(base != null && !base.feature && base.config.isEmpty() && base.uses.isEmpty());
        checked(!base.splitRequired || members.size() > 1);
        checked(selectedAbi.isEmpty() ? abis.isEmpty() : abis.equals(Set.of(selectedAbi)));
        Set<String> exposedTypes = new HashSet<>();
        for (Member item : members) {
            checked(item.version == base.version && item.major == base.major);
            // A configuration targets the base (absent configForSplit) or a feature.
            // Only a feature split may depend on another feature.
            checked(!item.feature || item.config.isEmpty());
            checked(item.feature || item.uses.isEmpty());
            checked(item.split.isEmpty() || !item.splitRequired);
            checked(!item.types.stream().anyMatch(type -> isAbiType(type) && !item.abis.contains(selectedAbi)));
            for (String type : item.types) {
                if (isAbiType(type)) {
                    String owner = type.equals("abi") ? "" : type.substring(0, type.length() - 5);
                    if (owner.equals("base")) owner = "";
                    checked(!item.feature && !item.split.isEmpty() && owner.equals(item.config)
                            && !exposedTypes.contains(type));
                }
            }
            exposedTypes.addAll(item.types);
            if (!item.config.isEmpty()) requireFeature(byId, item.config);
            if (!item.uses.isEmpty()) {
                Set<String> seen = new HashSet<>(Set.of(item.split));
                for (String current = item.uses; !current.isEmpty();) {
                    checked(seen.add(current));
                    current = requireFeature(byId, current).uses;
                }
            }
        }
        for (Member item : members) checked(exposedTypes.containsAll(item.requiredTypes));
    }

    static Member parse(byte[] bytes, Set<String> abis) throws IOException {
        checked(bytes.length >= 8 && bytes.length <= 1024 * 1024 && ABIS.containsAll(abis));
        ByteBuffer doc = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
        checked(u16(doc, 0) == 3 && u16(doc, 2) == 8 && doc.getInt(4) == bytes.length);
        Pool strings = null;
        Map<String, Value> root = new HashMap<>();
        ArrayDeque<QName> elements = new ArrayDeque<>();
        ArrayDeque<QName> namespaces = new ArrayDeque<>();
        boolean hadRoot = false;
        int[] resourceMap = null;
        QName uses = new QName("", "uses-split");
        String dist = "http://schemas.android.com/apk/distribution";
        QName module = new QName(dist, "module");
        QName delivery = new QName(dist, "delivery");
        QName application = new QName("", "application");
        int modules = 0, applications = 0, deliveries = 0;
        boolean assetPack = false, noCode = false, installTime = false, otherContent = false;
        String requires = "";
        for (int at = 8; at < bytes.length;) {
            checked(bytes.length - at >= 8);
            int kind = u16(doc, at), header = u16(doc, at + 2), chunkSize = doc.getInt(at + 4);
            checked(header >= 8 && chunkSize >= header && chunkSize <= bytes.length - at && chunkSize % 4 == 0);
            ByteBuffer chunk = doc.slice(at, chunkSize).order(ByteOrder.LITTLE_ENDIAN);
            if (kind == 1) {
                checked(at == 8);
                strings = new Pool(chunk, header);
            } else if (kind == 0x180) {
                checked(strings != null && resourceMap == null && !hadRoot && header == 8);
                int count = (chunkSize - header) / 4;
                checked(count <= strings.offsets.size());
                resourceMap = new int[count];
                for (int i = 0; i < count; i++) resourceMap[i] = chunk.getInt(header + i * 4);
            } else if (kind == 0x100 || kind == 0x101) {
                checked(strings != null && header == 16 && chunkSize == 24);
                QName ns = new QName(strings.getOptional(chunk.getInt(16)), strings.get(chunk.getInt(20)));
                if (kind == 0x100) { checked(namespaces.size() < 32); namespaces.push(ns); }
                else checked(!namespaces.isEmpty() && namespaces.pop().equals(ns));
            } else if (kind == 0x102) {
                checked(strings != null && header == 16 && chunkSize >= 36 && elements.size() < 64);
                QName element = new QName(strings.getOptional(chunk.getInt(16)), strings.get(chunk.getInt(20)));
                boolean top = elements.isEmpty();
                checked(!top || (!hadRoot && element.equals(new QName("", "manifest"))));
                boolean isUses = elements.size() == 1 && element.equals(uses);
                boolean isModule = elements.size() == 1 && element.equals(module);
                boolean isApplication = elements.size() == 1 && element.equals(application);
                if (isModule) modules++;
                else if (isApplication) applications++;
                else if (elements.size() == 2 && module.equals(elements.peek()) && element.equals(delivery)) deliveries++;
                else if (elements.size() == 3 && delivery.equals(elements.peek())
                        && elements.contains(module) && element.equals(new QName(dist, "install-time"))) installTime = true;
                else if (!top && !(elements.size() == 2 && module.equals(elements.peek())
                        && element.equals(new QName(dist, "fusing")))) otherContent = true;
                checked(elements.size() != 1 || !element.local.equals("overlay"));
                int attrStart = u16(chunk, 24), attrWidth = u16(chunk, 26), attrCount = u16(chunk, 28);
                checked(attrWidth == 20 && attrStart >= 20 && attrCount <= 512
                        && 16 + attrStart + attrCount * attrWidth == chunkSize);
                Set<QName> attrs = new HashSet<>();
                for (int index = 0, start = 16 + attrStart; index < attrCount; index++, start += attrWidth) {
                    int nameIndex = chunk.getInt(start + 4);
                    QName attr = new QName(strings.getOptional(chunk.getInt(start)), strings.get(nameIndex));
                    int resource = resourceMap == null || nameIndex >= resourceMap.length ? 0 : resourceMap[nameIndex];
                    checked(attrs.add(attr) && u16(chunk, start + 12) == 8 && chunk.get(start + 14) == 0);
                    Value v = new Value(Byte.toUnsignedInt(chunk.get(start + 15)), chunk.getInt(start + 16));
                    if (isModule && attr.equals(new QName(dist, "type")) && v.type == 3)
                        assetPack = "asset-pack".equals(asString(strings, v));
                    if (isApplication && attrCount == 1 && attr.equals(new QName(ANDROID, "hasCode"))
                            && resource == 0x0101000c && v.type == 0x12 && v.data == 0) noCode = true;
                    if (top && ROOT_KEYS.contains(attr.local)) {
                        boolean platform = !UNQUALIFIED.contains(attr.local);
                        checked((platform ? ANDROID : "").equals(attr.ns));
                        checked(resource == (platform ? PUBLIC_ID.get(attr.local) : 0));
                        root.put(attr.local, v);
                    }
                    if (isUses && attr.local.equals("name")) {
                        checked(ANDROID.equals(attr.ns) && resource == PUBLIC_ID.get("name") && requires.isEmpty());
                        requires = asString(strings, v);
                        checked(SPLIT.matcher(requires).matches());
                    }
                }
                if (isUses) checked(attrs.contains(new QName(ANDROID, "name")));
                hadRoot = true;
                elements.push(element);
            } else if (kind == 0x103) {
                checked(strings != null && header == 16 && chunkSize == 24 && !elements.isEmpty());
                checked(elements.pop().equals(new QName(strings.getOptional(chunk.getInt(16)), strings.get(chunk.getInt(20)))));
            } else {
                // Manifest package identity needs no mixed text or foreign chunks.
                throw new IOException("unsupported signed manifest chunk");
            }
            at += chunkSize;
        }
        checked(hadRoot && elements.isEmpty() && namespaces.isEmpty());
        String pkg = asString(strings, root.get("package"));
        checked(pkg.length() <= 255 && PACKAGE.matcher(pkg).matches());
        String split = optionalString(strings, root.get("split"));
        String config = optionalString(strings, root.get("configForSplit"));
        checked((split.isEmpty() || SPLIT.matcher(split).matches()) && (config.isEmpty() || SPLIT.matcher(config).matches()));
        return new Member(pkg, asInt(root.get("versionCode"), 0), asInt(root.get("versionCodeMajor"), 0),
                split, config, requires, asBool(root.get("isFeatureSplit")), asBool(root.get("isSplitRequired")),
                types(optionalString(strings, root.get("requiredSplitTypes"))),
                types(optionalString(strings, root.get("splitTypes"))), Set.copyOf(abis),
                modules == 1 && applications == 1 && deliveries == 1 && assetPack && noCode && installTime && !otherContent);
    }

    private static Member requireFeature(Map<String, Member> items, String id) throws IOException {
        Member m = items.get(id);
        checked(m != null && m.feature);
        return m;
    }
    private static boolean isAbiType(String type) { return type.equals("abi") || type.endsWith("__abi"); }

    private static Set<String> types(String list) throws IOException {
        if (list.isEmpty()) return Set.of();
        Set<String> result = new HashSet<>();
        for (String value : list.split(",", -1)) checked(SPLIT.matcher(value).matches() && result.add(value));
        return Set.copyOf(result);
    }

    private static int asInt(Value value, int def) throws IOException {
        if (value == null) return def;
        checked(value.type == 0x10 || value.type == 0x11);
        return value.data;
    }

    private static boolean asBool(Value value) throws IOException {
        if (value == null) return false;
        checked(value.type == 0x12);
        return value.data != 0;
    }
    private static String optionalString(Pool pool, Value value) throws IOException {
        return value == null ? "" : asString(pool, value);
    }
    private static String asString(Pool pool, Value value) throws IOException {
        checked(value != null && value.type == 3);
        return pool.get(value.data);
    }
    private static int u16(ByteBuffer b, int at) { return Short.toUnsignedInt(b.getShort(at)); }
    private static void checked(boolean ok) throws IOException {
        if (!ok) throw new IOException("signed APK package/split identity rejected");
    }

    private static final class Pool {
        final ByteBuffer data;
        final List<Integer> offsets = new ArrayList<>();
        final boolean utf8;
        final int start;
        Pool(ByteBuffer chunk, int header) throws IOException {
            checked(header == 28 && chunk.limit() >= header);
            int count = chunk.getInt(8), styles = chunk.getInt(12), flags = chunk.getInt(16);
            start = chunk.getInt(20);
            checked(count > 0 && count <= 16384 && styles == 0 && chunk.getInt(24) == 0
                    && (flags & ~0x101) == 0 && start >= header + count * 4 && start < chunk.limit());
            for (int i = 0; i < count; i++) {
                int offset = chunk.getInt(header + i * 4);
                checked(offset >= 0 && offset < chunk.limit() - start);
                offsets.add(offset);
            }
            data = chunk;
            utf8 = (flags & 0x100) != 0;
        }
        String getOptional(int index) throws IOException { return index == -1 ? "" : get(index); }
        String get(int index) throws IOException {
            checked(index >= 0 && index < offsets.size());
            int at = start + offsets.get(index);
            int boundary = data.limit();
            int length;
            int chars;
            if (utf8) {
                int n = u8(at++);
                chars = n < 128 ? n : ((n & 127) << 8) | u8(at++);
                n = u8(at++);
                length = n < 128 ? n : ((n & 127) << 8) | u8(at++);
                checked(length < boundary - at && u8(at + length) == 0);
            } else {
                checked(boundary - at >= 2);
                chars = u16(data, at);
                at += 2;
                if (chars >= 32768) {
                    checked(boundary - at >= 2);
                    chars = ((chars & 32767) << 16) | u16(data, at);
                    at += 2;
                }
                checked(chars <= 32768 && boundary - at >= 2 && chars <= (boundary - at - 2) / 2);
                length = chars * 2;
                checked(u16(data, at + length) == 0);
            }
            ByteBuffer encoded = data.slice(at, length);
            String decoded;
            try {
                decoded = (utf8 ? StandardCharsets.UTF_8 : StandardCharsets.UTF_16LE).newDecoder()
                        .decode(encoded).toString();
            } catch (CharacterCodingException invalid) {
                throw new IOException("invalid signed manifest string", invalid);
            }
            checked(decoded.length() == chars && !decoded.contains("\0"));
            return decoded;
        }
        private int u8(int at) throws IOException {
            checked(at < data.limit());
            return Byte.toUnsignedInt(data.get(at));
        }
    }

    private InstallIdentity() {}
}
