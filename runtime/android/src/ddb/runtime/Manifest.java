package ddb.runtime;

import android.content.Intent;
import android.content.res.Resources;
import android.os.Bundle;
import ddb.runtime.XmlReport.Element;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

import static ddb.runtime.XmlReport.number;
import static ddb.runtime.XmlReport.refuse;
import static ddb.runtime.XmlReport.text;

/** What an app says about itself, as far as it takes to start it. */
final class Manifest {
    private static final Pattern CLASS = Pattern.compile("[A-Za-z_$][A-Za-z_$0-9]*(?:\\.[A-Za-z_$][A-Za-z_$0-9]*)*");
    private static final Pattern PACKAGE = Pattern.compile("[A-Za-z_][A-Za-z_0-9]*(?:\\.[A-Za-z_][A-Za-z_0-9]*)+");
    private static final Pattern AUTHORITY = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_.-]*");
    private static final Pattern DECIMAL_FRACTION = Pattern.compile("-?[0-9]{1,10}\\.[0-9]{1,10}");
    private static final int MAX_MANIFEST_BYTES = 192 * 1024;
    private static final int MAX_RESOURCES_BYTES = 1024 * 1024;
    private static final int MAX_PACKAGE = 192;
    private static final int MAX_NAME = 240;
    private static final int MAX_PROVIDERS = 32;
    private static final int MAX_AUTHORITIES = 512;
    private static final int MAX_AUTHORITY_COUNT = 16;
    private static final int MAX_METADATA = 128;
    private static final int MAX_SDK = 1000;
    private static final int SDK_WITH_FACTORIES = 28;
    private static final int SDK_WITH_EXPLICIT_EXPORTED = 31;

    private static final String APPLICATION = "android.app.Application";
    private static final String FACTORY = "android.app.AppComponentFactory";
    /** The launcher may want another Activity than the manifest does. */
    private static final String ACTIVITY_PROPERTY = "ddb.activity";
    /** Unity shows its logo in a way that needs more of Android than there is. */
    private static final String UNITY_SPLASH = "unity.splash-enable";
    /** These libraries start in the background, with parts of Android that are missing. */
    private static final String STARTUP = "androidx.startup";
    private static final Set<String> UNSUPPORTED_STARTUP = new HashSet<>(Arrays.asList("androidx.work.WorkManagerInitializer",
            "androidx.emoji2.text.EmojiCompatInitializer", "androidx.profileinstaller.ProfileInstallerInitializer"));

    static final class Provider {
        final String name;
        /** One or more, with semicolons between them. */
        final String authority;
        final int initOrder;
        final boolean grantsUris;
        final Bundle metadata;

        Provider(String name, String authority, int initOrder, boolean grantsUris, Bundle metadata) {
            this.name = name;
            this.authority = authority;
            this.initOrder = initOrder;
            this.grantsUris = grantsUris;
            this.metadata = metadata;
        }
    }

    /** An Activity, service or receiver. */
    static final class Component {
        final String tag;
        final String name;
        final String process;
        final boolean enabled;
        final boolean exported;
        final Bundle metadata;

        Component(String tag, String name, String process, boolean enabled, boolean exported, Bundle metadata) {
            this.tag = tag;
            this.name = name;
            this.process = process;
            this.enabled = enabled;
            this.exported = exported;
            this.metadata = metadata;
        }
    }

    final String packageName;
    final long versionCode;
    /** Null if it is not known. */
    final String versionName;
    final int minSdk;
    final int targetSdk;
    final Resources resources;
    final String applicationName;
    final String factoryName;
    final Bundle applicationMetadata;
    /** The label is one of these, or else unreadable or missing. */
    final int labelResource;
    final String labelText;
    final boolean labelUnreadable;
    final String activityName;
    final Bundle activityMetadata;
    /** In the order in which they start. */
    final List<Provider> providers;
    /** The others, by class name. Apps may ask about them, and libraries keep notes in their metadata. */
    final Map<String, Component> components = new HashMap<>();
    /** What the app asks Android to be allowed. */
    final Set<String> permissions = new LinkedHashSet<>();

    static Manifest read(Path manifest, Path resources) throws IOException {
        return new Manifest(report(manifest, MAX_MANIFEST_BYTES), report(resources, MAX_RESOURCES_BYTES));
    }

    private static String report(Path path, int most) throws IOException {
        try (InputStream in = Files.newInputStream(path)) {
            byte[] data = in.readNBytes(most + 1);
            if (data.length > most) throw refuse(path.getFileName() + " is too large");
            return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(data)).toString();
        }
    }

    Manifest(String manifestReport, String resourceReport) {
        Element root = XmlReport.parse(manifestReport);
        if (!root.tag.equals("manifest") || root.plain("split") != null) throw refuse("not the manifest of a base APK");
        if (root.android("sharedUserId") != null) throw refuse("it shares its user with other apps");
        packageName = text(root.plain("package"));
        if (packageName.length() > MAX_PACKAGE || !PACKAGE.matcher(packageName).matches()) throw refuse("invalid package name");
        resources = ResourceReport.parse(packageName, resourceReport);

        int major = number(root.android("versionCodeMajor"), 0);
        if (major < 0) throw refuse("negative version");
        versionCode = (long) major << 32 | Integer.toUnsignedLong(number(root.android("versionCode"), 0));
        versionName = displayText(root.android("versionName"));
        Element sdk = root.only("uses-sdk");
        minSdk = number(sdk.android("minSdkVersion"), 1);
        targetSdk = number(sdk.android("targetSdkVersion"), minSdk);
        if (minSdk < 1 || targetSdk < minSdk || targetSdk > MAX_SDK) throw refuse("invalid Android version");

        Element application = root.only("application");
        checkSplits(root, application);
        if (!flag(application.android("enabled"), true)) throw refuse("it is disabled");
        checkProcess(application);
        if (application.android("classLoader") != null || application.android("zygotePreloadName") != null)
            throw refuse("it wants its own class loader or zygote");
        applicationName = className(application.android("name"), APPLICATION);
        factoryName = className(application.android("appComponentFactory"), FACTORY);
        if (!factoryName.equals(FACTORY) && targetSdk < SDK_WITH_FACTORIES) throw refuse("its Android version has no component factories");
        applicationMetadata = metadata(application);

        String label = application.android("label");
        int resource = 0;
        String literal = null;
        boolean unreadable = false;
        try {
            if (label != null && XmlReport.isResource(label)) resource = XmlReport.resource(label);
            else if (label != null) literal = text(label);
        } catch (IllegalArgumentException odd) {
            unreadable = true;
        }
        labelResource = resource;
        labelText = literal;
        labelUnreadable = unreadable;

        Element activity = launcher(application);
        activityName = System.getProperty(ACTIVITY_PROPERTY, className(activity.android("name"), null));
        activityMetadata = metadata(activity);
        providers = providers(application);
        for (Element child : application.children) addComponent(child);
        for (Element child : root.children)
            if (child.tag.startsWith("uses-permission") && child.android("name") != null) permissions.add(text(child.android("name")));
    }

    /** The app can start without these, so what is wrong with them only matters to who asks. */
    private void addComponent(Element element) {
        if (!element.tag.equals("activity") && !element.tag.equals("service") && !element.tag.equals("receiver")) return;
        try {
            String name = className(element.android("name"), null);
            String process = element.android("process") == null ? packageName : text(element.android("process"));
            boolean shown = element.children.stream().anyMatch(child -> child.tag.equals("intent-filter"));
            components.put(name, new Component(element.tag, name, process.startsWith(":") ? packageName + process : process,
                    flag(element.android("enabled"), true), flag(element.android("exported"), shown), metadata(element)));
        } catch (IllegalArgumentException unreadable) {
            System.err.println("DDB cannot read a component of the app: " + unreadable.getMessage());
        }
    }

    /** The APKs next to this one are checked elsewhere, but none may be code that the app cannot do without. */
    private void checkSplits(Element root, Element application) {
        String types = root.android("splitTypes");
        if (root.children.stream().anyMatch(child -> child.tag.equals("uses-split")) || (types != null && !text(types).isEmpty())
                || flag(application.android("isSplitRequired"), false) || flag(root.android("isolatedSplits"), false))
            throw refuse("its base APK requires others");
    }

    /** The one enabled Activity that a home screen would show. */
    private Element launcher(Element application) {
        Element found = null;
        for (Element child : application.children) {
            boolean alias = child.tag.equals("activity-alias");
            if (!(alias || child.tag.equals("activity")) || !isLauncher(child) || !flag(child.android("enabled"), true)) continue;
            if (alias) throw refuse("its Activity has another name");
            if (found != null) throw refuse("it has more than one Activity to start");
            found = child;
        }
        if (found == null) throw refuse("it has no Activity to start");
        String exported = found.android("exported");
        if (exported == null && targetSdk >= SDK_WITH_EXPLICIT_EXPORTED) throw refuse("its Activity does not say if it is exported");
        if (!flag(exported, true) || found.android("permission") != null || application.android("permission") != null)
            throw refuse("its Activity may not be started from outside");
        checkProcess(found);
        return found;
    }

    private static boolean isLauncher(Element activity) {
        for (Element filter : activity.children) {
            if (!filter.tag.equals("intent-filter") || !names(filter, "action", Intent.ACTION_MAIN)
                    || !names(filter, "category", Intent.CATEGORY_LAUNCHER)) continue;
            if (filter.children.stream().anyMatch(child -> child.tag.equals("data"))) throw refuse("its Activity requires data");
            return true;
        }
        return false;
    }
    private static boolean names(Element filter, String tag, String wanted) {
        return filter.children.stream().anyMatch(child ->
                child.tag.equals(tag) && child.android("name") != null && text(child.android("name")).equals(wanted));
    }

    private List<Provider> providers(Element application) {
        List<Provider> found = new ArrayList<>();
        Set<String> names = new HashSet<>();
        Set<String> authorities = new HashSet<>();
        for (Element child : application.children) {
            if (!child.tag.equals("provider") || !flag(child.android("enabled"), true)) continue;
            if (found.size() == MAX_PROVIDERS) throw refuse("too many providers");
            checkProcess(child);
            String name = className(child.android("name"), null);
            if (!names.add(name)) throw refuse("the same provider twice");
            String authority = text(child.android("authorities"));
            String[] parts = authority.split(";", -1);
            if (authority.length() > MAX_AUTHORITIES || parts.length > MAX_AUTHORITY_COUNT) throw refuse("too many provider authorities");
            for (String part : parts)
                if (!AUTHORITY.matcher(part).matches() || !authorities.add(part)) throw refuse("invalid or repeated provider authority");
            found.add(new Provider(name, authority, number(child.android("initOrder"), 0),
                    flag(child.android("grantUriPermissions"), false), metadata(child)));
        }
        // Those with the same number stay in the order of the manifest.
        found.sort(Comparator.comparingInt((Provider provider) -> provider.initOrder).reversed());
        return Collections.unmodifiableList(found);
    }

    private void checkProcess(Element component) {
        String process = component.android("process");
        if (process != null && !text(process).equals(packageName)) throw refuse("it needs more than one process");
    }

    /** The full name of a class, of which the manifest may leave out the package. */
    private String className(String raw, String fallback) {
        if (raw == null && fallback == null) throw refuse("a component without a name");
        if (raw == null) return fallback;
        String name = text(raw);
        if (name.startsWith(".")) name = packageName + name;
        else if (!name.contains(".")) name = packageName + "." + name;
        if (name.length() > MAX_NAME || !CLASS.matcher(name).matches()) throw refuse("invalid class name");
        return name;
    }

    private Bundle metadata(Element owner) {
        Bundle all = new Bundle();
        for (Element child : owner.children) {
            if (!child.tag.equals("meta-data")) continue;
            String key = text(child.android("name"));
            String value = child.android("value");
            String resource = child.android("resource");
            if (key.isEmpty() || key.length() > MAX_NAME || all.size() == MAX_METADATA && !all.containsKey(key)
                    || (value == null) == (resource == null) || !child.children.isEmpty())
                throw refuse("incomplete or too much metadata");
            // As in Android, the last one with a name counts.
            put(all, key, resource != null ? (Object) XmlReport.resource(resource) : metadataValue(value));
        }
        return all;
    }

    private Object metadataValue(String raw) {
        if (XmlReport.isResource(raw)) return resources.ddbValue(XmlReport.resource(raw));
        if (raw.startsWith("\"")) return text(raw);
        if (raw.equals("true") || raw.equals("false")) return Boolean.valueOf(raw);
        if (DECIMAL_FRACTION.matcher(raw).matches()) return Float.valueOf(raw);
        return number(raw, 0);
    }

    private static void put(Bundle all, String key, Object value) {
        if (key.equals(UNITY_SPLASH)) all.putBoolean(key, false);
        else if (value instanceof Integer) all.putInt(key, (Integer) value);
        else if (value instanceof Boolean) all.putBoolean(key, (Boolean) value);
        else if (value instanceof Float) all.putFloat(key, (Float) value);
        else if (value instanceof Resources.PackedFile) all.putString(key, value.toString());
        else if (value instanceof String) {
            if (!(STARTUP.equals(value) && UNSUPPORTED_STARTUP.contains(key))) all.putString(key, (String) value);
        } else throw refuse("metadata " + key + " has an unknown value");
    }

    private boolean flag(String raw, boolean fallback) {
        if (raw == null) return fallback;
        Object value = XmlReport.isResource(raw) ? resources.ddbValue(XmlReport.resource(raw)) : raw;
        if (value instanceof Boolean) return (Boolean) value;
        if (raw.equals("true") || raw.equals("false")) return Boolean.parseBoolean(raw);
        throw refuse("expected true or false in the manifest");
    }

    /** For people only, so it may also be missing. */
    private String displayText(String raw) {
        if (raw == null) return null;
        try {
            return XmlReport.isResource(raw) ? resources.getString(XmlReport.resource(raw)) : text(raw);
        } catch (IllegalArgumentException | Resources.NotFoundException unknown) {
            return null;
        }
    }
}
