package ddb.runtime;

import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.ComponentInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.content.pm.ServiceInfo;
import android.content.res.Resources;
import android.os.Bundle;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Answers from the app's manifest. Every answer is a new object, which the app may change. */
final class AppPackageManager extends PackageManager {
    private static final Set<String> HARMLESS = new HashSet<>(Arrays.asList("android.permission.INTERNET",
            "android.permission.ACCESS_NETWORK_STATE", "android.permission.ACCESS_WIFI_STATE", "android.permission.WAKE_LOCK", "android.permission.VIBRATE"));
    private final Manifest manifest;

    AppPackageManager(Manifest manifest) { this.manifest = manifest; }

    @Override public ApplicationInfo getApplicationInfo(String name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        return applicationInfo(metadata);
    }

    @Override public PackageInfo getPackageInfo(String name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        PackageInfo info = new PackageInfo();
        info.packageName = manifest.packageName;
        info.versionName = manifest.versionName;
        info.setLongVersionCode(manifest.versionCode);
        info.applicationInfo = applicationInfo(metadata);
        if ((flags & GET_PERMISSIONS) != 0) info.requestedPermissions = manifest.permissions.toArray(new String[0]);
        return info;
    }

    @Override public ActivityInfo getActivityInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        return component(new ActivityInfo(), "activity", name, metadata);
    }
    @Override public ActivityInfo getReceiverInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        return component(new ActivityInfo(), "receiver", name, metadata);
    }
    @Override public ServiceInfo getServiceInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        return component(new ServiceInfo(), "service", name, metadata);
    }
    private <T extends ComponentInfo> T component(T info, String tag, ComponentName name, boolean metadata) throws NameNotFoundException {
        Manifest.Component found = manifest.components.get(name.getClassName());
        if (found == null || !found.tag.equals(tag)) throw new NameNotFoundException("unknown " + tag + " " + name.getClassName());
        fill(info, found.name, metadata, found.metadata);
        info.processName = found.process;
        info.enabled = found.enabled;
        info.exported = found.exported;
        return info;
    }

    /** What the app asks for is allowed if it does no more than what every app can do here. */
    @Override public int checkPermission(String permission, String name) {
        boolean harmless = HARMLESS.contains(permission) || permission.startsWith(manifest.packageName + ".");
        return manifest.packageName.equals(name) && harmless && manifest.permissions.contains(permission) ? PERMISSION_GRANTED : PERMISSION_DENIED;
    }

    @Override public ProviderInfo getProviderInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean metadata = wantsMetadata(flags);
        requireOwn(name);
        for (Manifest.Provider provider : manifest.providers)
            if (provider.name.equals(name.getClassName())) return providerInfo(provider, metadata);
        throw new NameNotFoundException("unknown provider " + name.getClassName());
    }

    @Override public ProviderInfo resolveContentProvider(String authority, int flags) {
        boolean metadata = wantsMetadata(flags);
        for (Manifest.Provider provider : manifest.providers)
            for (String own : provider.authority.split(";"))
                if (own.equals(authority)) return providerInfo(provider, metadata);
        return null;
    }

    @Override public Intent getLaunchIntentForPackage(String name) {
        if (!manifest.packageName.equals(name)) return null;
        return new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .setComponent(new ComponentName(manifest.packageName, manifest.activityName));
    }

    @Override public Resources getResourcesForApplication(String name) throws NameNotFoundException {
        requireOwn(name);
        return manifest.resources;
    }

    @Override public CharSequence getApplicationLabel(ApplicationInfo info) {
        if (info == null || !manifest.packageName.equals(info.packageName)) throw new IllegalArgumentException("not this app");
        if (manifest.labelUnreadable) throw new Resources.NotFoundException("the app's label is unreadable");
        if (manifest.labelText != null) return manifest.labelText;
        if (manifest.labelResource != 0) return manifest.resources.getText(manifest.labelResource);
        return manifest.packageName;
    }

    ProviderInfo providerInfo(Manifest.Provider provider, boolean metadata) {
        ProviderInfo info = new ProviderInfo();
        fill(info, provider.name, metadata, provider.metadata);
        info.authority = provider.authority;
        info.initOrder = provider.initOrder;
        info.grantUriPermissions = provider.grantsUris;
        return info;
    }

    ApplicationInfo applicationInfo(boolean metadata) {
        ApplicationInfo info = new ApplicationInfo();
        info.packageName = manifest.packageName;
        info.processName = manifest.packageName;
        info.name = manifest.applicationName;
        info.className = manifest.applicationName;
        info.appComponentFactory = manifest.factoryName;
        info.minSdkVersion = manifest.minSdk;
        info.targetSdkVersion = manifest.targetSdk;
        info.nativeLibraryDir = NativeLoad.LIBRARY_FOLDER;
        info.sourceDir = info.publicSourceDir = NativeLoad.LIBRARY_FOLDER + "/base.apk";
        info.dataDir = AppStorage.root().resolve(manifest.packageName).toString();
        info.labelRes = manifest.labelResource;
        info.nonLocalizedLabel = manifest.labelText;
        info.metaData = metadata ? copy(manifest.applicationMetadata) : null;
        return info;
    }

    private void fill(ComponentInfo info, String name, boolean metadata, Bundle own) {
        info.packageName = manifest.packageName;
        info.processName = manifest.packageName;
        info.name = name;
        info.applicationInfo = applicationInfo(metadata);
        info.metaData = metadata ? copy(own) : null;
    }

    /** Android has null for none. */
    private static Bundle copy(Bundle metadata) { return metadata.size() == 0 ? null : new Bundle(metadata); }

    private void requireOwn(String name) throws NameNotFoundException {
        if (!manifest.packageName.equals(name)) throw new NameNotFoundException("no other app is installed: " + name);
    }
    private void requireOwn(ComponentName component) throws NameNotFoundException {
        if (component == null) throw new NameNotFoundException("no component");
        requireOwn(component.getPackageName());
    }

    private static boolean wantsMetadata(int flags) {
        int unknown = flags & ~(GET_META_DATA | GET_PERMISSIONS);
        if (unknown != 0) Missing.used("package flags " + Integer.toHexString(unknown));
        return (flags & GET_META_DATA) != 0;
    }
}
